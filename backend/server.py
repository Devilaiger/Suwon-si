"""
Global Chat & Tool-Call System — gRPC Server Implementation
Governed by: Agents/global_chat_tool_call_grpc_contract.md & production_architecture_operations_guide.md
"""

import os
import sqlite3
import sys
import time
import json
import uuid
import asyncio
import grpc
from functools import wraps
from pathlib import Path

import chat_system_pb2 as pb2
import chat_system_pb2_grpc as pb2_grpc
from db import DatabaseManager
from storage import BlobStoreManager
from orchestrator import MultiAgentOrchestrator
from suwon_engine.store import SOLO_AGENT_PREFIX

def rpc_errors(fn):
    @wraps(fn)
    async def wrapped(self, request, context):
        try:
            return await fn(self, request, context)
        except PermissionError:
            await context.abort(grpc.StatusCode.PERMISSION_DENIED, "Access denied")
        except (ValueError, LookupError, TypeError):
            await context.abort(grpc.StatusCode.INVALID_ARGUMENT, "Invalid request")
        except asyncio.QueueFull:
            await context.abort(grpc.StatusCode.RESOURCE_EXHAUSTED, "Service busy")
    return wrapped

class ChatOrchestratorService(pb2_grpc.ChatOrchestratorServicer):
    def __init__(self, db: DatabaseManager, storage: BlobStoreManager, orchestrator: MultiAgentOrchestrator, principal_id: str):
        self.db = db
        self.storage = storage
        self.orchestrator = orchestrator
        self.principal_id = principal_id
        self.collaboration = None
        self.engine = None

    @rpc_errors
    async def Handshake(self, request: pb2.HandshakeRequest, context: grpc.aio.ServicerContext) -> pb2.HandshakeResponse:
        if request.client_protocol_version != 1:
            await context.abort(grpc.StatusCode.FAILED_PRECONDITION, "Unsupported protocol version")
        return pb2.HandshakeResponse(
            server_protocol_version=1,
            db_schema_version=1,
            max_message_bytes=8 * 1024 * 1024,
            blob_store_root=self.storage.blobs_dir
        )

    @rpc_errors
    async def ListRooms(self, request: pb2.ListRoomsRequest, context: grpc.aio.ServicerContext) -> pb2.ListRoomsResponse:
        rows = await self.db.fetch_all("""SELECT r.* FROM rooms r JOIN room_participants rp ON rp.room_id=r.id
            WHERE rp.participant_id=? AND (r.is_archived=0 OR ?=1) ORDER BY r.updated_at_ms DESC LIMIT 200""",
            (self.principal_id, int(request.include_archived)))
        rooms = []
        for r in rows:
            rk = pb2.ROOM_KIND_MULTI_AGENT if r["room_kind"] == "MULTI_AGENT" else pb2.ROOM_KIND_DIRECT if r["room_kind"] == "DIRECT" else pb2.ROOM_KIND_GLOBAL_CHANNEL
            rooms.append(pb2.Room(
                id=r["id"],
                title=r["title"],
                room_kind=rk,
                max_consecutive_agent_hops=r["max_consecutive_agent_hops"],
                max_tool_calls_per_turn=r["max_tool_calls_per_turn"],
                is_archived=bool(r["is_archived"]),
                metadata_json=r["metadata_json"],
                created_at_ms=r["created_at_ms"],
                updated_at_ms=r["updated_at_ms"]
            ))
        return pb2.ListRoomsResponse(rooms=rooms)

    @rpc_errors
    async def CreateRoom(self, request: pb2.CreateRoomRequest, context: grpc.aio.ServicerContext) -> pb2.CreateRoomResponse:
        now_ms = int(time.time() * 1000)
        room_id = f"room-{uuid.uuid4()}"
        rk_str = "MULTI_AGENT" if request.room_kind == pb2.ROOM_KIND_MULTI_AGENT else "DIRECT" if request.room_kind == pb2.ROOM_KIND_DIRECT else "GLOBAL_CHANNEL"
        hops = request.max_consecutive_agent_hops if request.HasField("max_consecutive_agent_hops") else 8
        tools = request.max_tool_calls_per_turn if request.HasField("max_tool_calls_per_turn") else 12
        if request.room_kind not in (1,2,3) or not request.title.strip() or len(request.title)>200 or not 1<=hops<=100 or not 0<=tools<=200:
            raise ValueError("Invalid room")

        await self.db.execute_write(
            """INSERT INTO rooms (id, title, room_kind, max_consecutive_agent_hops, max_tool_calls_per_turn, created_at_ms, updated_at_ms)
               VALUES (?, ?, ?, ?, ?, ?, ?)""",
            (room_id, request.title, rk_str, hops, tools, now_ms, now_ms)
        )
        await self.db.execute_write("INSERT INTO room_participants VALUES(?,?,'OWNER',1,?)", (room_id,self.principal_id,now_ms))
        return pb2.CreateRoomResponse(
            room=pb2.Room(
                id=room_id,
                title=request.title,
                room_kind=request.room_kind,
                max_consecutive_agent_hops=hops,
                max_tool_calls_per_turn=tools,
                created_at_ms=now_ms,
                updated_at_ms=now_ms
            )
        )

    @rpc_errors
    async def ListParticipants(self, request: pb2.ListParticipantsRequest, context: grpc.aio.ServicerContext) -> pb2.ListParticipantsResponse:
        if request.room_id:
            await self.db.require_member(request.room_id, self.principal_id)
            rows = await self.db.fetch_all("""
                SELECT p.* FROM participants p
                JOIN room_participants rp ON p.id = rp.participant_id
                WHERE rp.room_id = ? AND p.is_active = 1
            """, (request.room_id,))
        else:
            rows = await self.db.fetch_all("SELECT * FROM participants WHERE is_active = 1")
        parts = []
        for r in rows:
            pt = pb2.PRINCIPAL_TYPE_HUMAN if r["principal_type"] == "HUMAN" else \
                 pb2.PRINCIPAL_TYPE_PRIMARY_AI if r["principal_type"] == "PRIMARY_AI" else \
                 pb2.PRINCIPAL_TYPE_EXTERNAL_AGENT if r["principal_type"] == "EXTERNAL_AGENT" else pb2.PRINCIPAL_TYPE_SYSTEM
            tool_list = json.loads(r["tool_allowlist_json"])
            parts.append(pb2.Participant(
                id=r["id"],
                principal_type=pt,
                display_name=r["display_name"],
                handle=r["handle"],
                provider_kind=r["provider_kind"],
                model_identifier=r["model_identifier"] or "",
                tool_allowlist=tool_list,
                is_active=bool(r["is_active"]),
                created_at_ms=r["created_at_ms"],
                updated_at_ms=r["updated_at_ms"]
            ))
        return pb2.ListParticipantsResponse(participants=parts)

    @rpc_errors
    async def RegisterParticipant(self, request: pb2.RegisterParticipantRequest, context: grpc.aio.ServicerContext) -> pb2.RegisterParticipantResponse:
        if request.principal_type not in (2,3) or not request.handle or len(request.handle)>80 or not request.display_name or len(request.display_name)>120:
            raise ValueError("Invalid participant")
        from orchestrator import TOOLS
        if any(tool not in TOOLS for tool in request.tool_allowlist):
            raise ValueError("Unknown or disabled tool")
        pt_str = "HUMAN" if request.principal_type == pb2.PRINCIPAL_TYPE_HUMAN else \
                 "PRIMARY_AI" if request.principal_type == pb2.PRINCIPAL_TYPE_PRIMARY_AI else "EXTERNAL_AGENT"
        row = await self.db.register_new_participant(
            display_name=request.display_name,
            handle=request.handle,
            principal_type=pt_str,
            provider_kind=request.provider_kind or "LOCAL",
            model_identifier=request.model_identifier,
            tools=list(request.tool_allowlist)
        )
        return pb2.RegisterParticipantResponse(
            participant=pb2.Participant(
                id=row["id"],
                principal_type=request.principal_type,
                display_name=row["display_name"],
                handle=row["handle"],
                provider_kind=row["provider_kind"],
                model_identifier=row["model_identifier"] or "",
                tool_allowlist=json.loads(row["tool_allowlist_json"]),
                is_active=bool(row["is_active"]),
                created_at_ms=row["created_at_ms"],
                updated_at_ms=row["updated_at_ms"]
            )
        )

    @rpc_errors
    async def FetchMessages(self, request: pb2.FetchMessagesRequest, context: grpc.aio.ServicerContext) -> pb2.FetchMessagesResponse:
        await self.db.require_member(request.room_id,self.principal_id)
        limit = min(max(request.limit or 50, 1), 200)
        if request.before_room_seq:
            rows = await self.db.fetch_all(
                "SELECT * FROM messages WHERE room_id = ? AND room_seq < ? ORDER BY room_seq DESC LIMIT ?",
                (request.room_id, request.before_room_seq, limit)
            )
        else:
            rows = await self.db.fetch_all(
                "SELECT * FROM messages WHERE room_id = ? ORDER BY room_seq DESC LIMIT ?",
                (request.room_id, limit)
            )

        messages = []
        for r in reversed(rows):
            st = pb2.PRINCIPAL_TYPE_HUMAN if r["sender_type"] == "HUMAN" else \
                 pb2.PRINCIPAL_TYPE_PRIMARY_AI if r["sender_type"] == "PRIMARY_AI" else \
                 pb2.PRINCIPAL_TYPE_EXTERNAL_AGENT if r["sender_type"] == "EXTERNAL_AGENT" else pb2.PRINCIPAL_TYPE_SYSTEM

            status = pb2.MESSAGE_STATUS_COMPLETED if r["status"] == "COMPLETED" else \
                     pb2.MESSAGE_STATUS_STREAMING if r["status"] == "STREAMING" else \
                     pb2.MESSAGE_STATUS_INTERRUPTED if r["status"] == "INTERRUPTED" else pb2.MESSAGE_STATUS_FAILED

            # Fetch any tool calls attached
            tool_rows = await self.db.fetch_all("SELECT * FROM tool_calls WHERE message_id = ?", (r["id"],))
            tool_records = []
            for tr in tool_rows:
                risk = pb2.TOOL_RISK_TIER_0_READ_SAFE if tr["risk_tier"] == "TIER_0_READ_SAFE" else \
                       pb2.TOOL_RISK_TIER_1_MUTATING if tr["risk_tier"] == "TIER_1_MUTATING" else pb2.TOOL_RISK_TIER_2_PRIVILEGED
                state = getattr(pb2, f"TOOL_CALL_STATE_{tr['state']}", pb2.TOOL_CALL_STATE_COMPLETED)
                tool_records.append(pb2.ToolCallRecord(
                    id=tr["id"],
                    room_id=tr["room_id"],
                    message_id=tr["message_id"],
                    caller_id=tr["caller_id"],
                    tool_name=tr["tool_name"],
                    risk_tier=risk,
                    state=state,
                    args_json=tr["args_json"],
                    args_sha256=tr["args_sha256"],
                    output_json=tr["output_json"] or "",
                    error_json=tr["error_json"] or "",
                    exit_code=tr["exit_code"],
                    duration_ms=tr["duration_ms"],
                    trace_id=tr["trace_id"],
                    requested_at_ms=tr["requested_at_ms"]
                ))

            messages.append(pb2.MessageRecord(
                id=r["id"],
                room_id=r["room_id"],
                room_seq=r["room_seq"],
                sender_id=r["sender_id"],
                sender_type=st,
                parent_message_id=r["parent_message_id"] or "",
                message_kind=pb2.MESSAGE_KIND_TEXT,
                status=status,
                content_text=r["content_text"],
                metadata_json=r["metadata_json"] or "{}",
                trace_id=r["trace_id"],
                created_at_ms=r["created_at_ms"],
                updated_at_ms=r["updated_at_ms"],
                tool_calls=tool_records
            ))

        return pb2.FetchMessagesResponse(messages=messages, has_more=len(rows) == limit)

    @rpc_errors
    async def SearchMessages(self, request: pb2.SearchMessagesRequest, context: grpc.aio.ServicerContext) -> pb2.SearchMessagesResponse:
        limit = min(request.limit or 20, 100)
        if len(request.query)>512:
            raise ValueError("Query too long")
        if request.room_id:
            await self.db.require_member(request.room_id,self.principal_id)
        rows = await self.db.fetch_all("""SELECT m.id,m.room_id,m.room_seq,m.sender_id,m.content_text
            FROM messages m JOIN room_participants rp ON rp.room_id=m.room_id
            WHERE rp.participant_id=? AND (?='' OR m.room_id=?) AND m.content_text LIKE ? LIMIT ?""",
            (self.principal_id,request.room_id,request.room_id,f"%{request.query}%",limit))
        hits = [
            pb2.SearchHit(
                message_id=r["id"],
                room_id=r["room_id"],
                room_seq=r["room_seq"],
                sender_id=r["sender_id"],
                snippet=r["content_text"][:120]
            )
            for r in rows
        ]
        return pb2.SearchMessagesResponse(hits=hits)

    async def StreamEvents(self, request_iterator, context):
        try:
            queue = self.orchestrator.subscribe()
        except ValueError:
            await context.abort(grpc.StatusCode.RESOURCE_EXHAUSTED,"Too many streams")
        async def read():
            window, count = time.monotonic(), 0
            async for event in request_iterator:
                if time.monotonic()-window >= 1:
                    window,count = time.monotonic(),0
                count += 1
                if count>20:
                    raise ValueError("Stream rate exceeded")
                kind = event.WhichOneof("event")
                if kind == "subscribe_room":
                    cmd = event.subscribe_room
                    await self.db.require_member(cmd.room_id,self.principal_id)
                    self.orchestrator.subscribers[queue].add(cmd.room_id)
                    if cmd.HasField("resume_after_room_seq"):
                        rows = await self.db.fetch_all("SELECT id FROM messages WHERE room_id=? AND room_seq>? ORDER BY room_seq LIMIT 129",
                            (cmd.room_id,cmd.resume_after_room_seq))
                        if len(rows)>128:
                            raise ValueError("Fetch paginated history before subscribing")
                        history = await self.FetchMessages(pb2.FetchMessagesRequest(room_id=cmd.room_id,limit=200),context)
                        for record in history.messages:
                            if record.room_seq>cmd.resume_after_room_seq:
                                queue.put_nowait(pb2.ServerStreamEvent(message_created=record))
                elif kind == "send_message":
                    cmd = event.send_message
                    if self.collaboration and cmd.client_nonce.startswith('usr-'):
                        await self.collaboration.route_local_message(self.principal_id,cmd.room_id,cmd.client_nonce,cmd.content_text,cmd.target_agent_ids)
                    else:
                        await self.orchestrator.handle_human_message(cmd,event.trace_id[:128] or str(uuid.uuid4()),self.principal_id)
                elif kind == "tool_approval":
                    await self.orchestrator.submit_tool_approval(event.tool_approval,self.principal_id)
                elif kind == "emergency_stop":
                    await self.EmergencyStopAll(event.emergency_stop,context)
                elif kind == "cancel_tool_call":
                    row = await self.db.fetch_one("SELECT room_id FROM tool_calls WHERE id=?",(event.cancel_tool_call.tool_call_id,))
                    if not row:
                        raise ValueError("Unknown tool")
                    await self.db.require_member(row["room_id"],self.principal_id,write=True)
                    active = self.orchestrator.call_tasks.get(event.cancel_tool_call.tool_call_id)
                    if active:
                        active[1].cancel()
                else:
                    raise ValueError("Unsupported stream command")
        reader = asyncio.create_task(read())
        try:
            # The desktop waits for response headers before sending commands.
            # An idle room can have no server events to carry those headers.
            await context.send_initial_metadata(())
            while not context.done():
                if reader.done():
                    reader.result()
                    break
                try:
                    event = await asyncio.wait_for(queue.get(),0.2)
                    if event is None:
                        await context.abort(grpc.StatusCode.RESOURCE_EXHAUSTED,"Slow subscriber; resume from history")
                    yield event
                except asyncio.TimeoutError:
                    continue
        except PermissionError:
            await context.abort(grpc.StatusCode.PERMISSION_DENIED,"Room access denied")
        except (ValueError,asyncio.QueueFull):
            await context.abort(grpc.StatusCode.RESOURCE_EXHAUSTED,"Invalid or excessive stream commands")
        finally:
            reader.cancel()
            await asyncio.gather(reader,return_exceptions=True)
            self.orchestrator.unsubscribe(queue)

    @rpc_errors
    async def SubmitToolApproval(self, request: pb2.SubmitToolApprovalRequest, context: grpc.aio.ServicerContext) -> pb2.SubmitToolApprovalResponse:
        return await self.orchestrator.submit_tool_approval(request,self.principal_id)

    @rpc_errors
    async def EmergencyStopAll(self, request: pb2.EmergencyStopAllRequest, context: grpc.aio.ServicerContext) -> pb2.EmergencyStopAllResponse:
        if request.room_id:
            await self.db.require_member(request.room_id,self.principal_id,write=True)
            if self.collaboration:
                await self.collaboration.gateway.stop_room(request.room_id)
            streams,calls = await self.orchestrator.stop(request.room_id)
        else:
            rooms = await self.db.fetch_all("SELECT room_id FROM room_participants WHERE participant_id=? AND room_role!='OBSERVER'",(self.principal_id,))
            streams,calls = 0,0
            for room in rooms:
                if self.collaboration:
                    await self.collaboration.gateway.stop_room(room['room_id'])
                a,b = await self.orchestrator.stop(room["room_id"])
                streams,calls = streams+a,calls+b
        # Stop all also stops the built-in engine's own work.
        if self.engine is not None:
            if request.room_id:
                await self.engine.stop_room(request.room_id)
            else:
                await self.engine.stop_all()
        return pb2.EmergencyStopAllResponse(cancelled_streams=streams,terminated_tool_calls=calls)

    # ── Built-in Harness engine ───────────────────────────────────────────

    def _engine(self):
        if self.engine is None:
            raise PermissionError('The built-in engine is not available')
        return self.engine

    def _provider_message(self, route) -> pb2.HarnessProvider:
        return pb2.HarnessProvider(
            id=route.provider_id,
            route_key=route.route,
            display_name=route.display_name,
            api=route.api,
            base_url=route.base_url,
            models=list(route.model_ids()),
            credential_ref=route.credential_ref or '',
            enabled=True)

    def _agent_message(self, agent) -> pb2.HarnessAgent:
        return pb2.HarnessAgent(
            id=agent['id'],
            display_name='Standard mode' if agent['id'].startswith(SOLO_AGENT_PREFIX)
            else agent['display_name'],
            provider_id=agent['provider_id'],
            model_id=agent['model_id'],
            workspace_path=agent['workspace_path'],
            instructions=agent['instructions'],
            skills=list(agent['skills']),
            tool_allowlist=list(agent['tool_allowlist']),
            approval_policy=agent['approval_policy'],
            enabled=agent['enabled'])

    def _run_message(self, run, engine_session_id='') -> pb2.HarnessRun:
        error = (run or {}).get('error') or {}
        return pb2.HarnessRun(
            id=run['id'],
            agent_id=run['agent_id'],
            session_id=run['session_id'],
            engine_session_id=engine_session_id,
            room_id=run['room_id'] or '',
            state=run['state'],
            prompt_text=run['prompt_text'],
            result_text=run['result_text'],
            error_message=str(error.get('message', '')) if error else '',
            created_at_ms=run['created_at_ms'],
            updated_at_ms=run['updated_at_ms'])

    @rpc_errors
    async def ListHarnessProviders(self, request: pb2.ListHarnessProvidersRequest, context: grpc.aio.ServicerContext) -> pb2.ListHarnessProvidersResponse:
        engine = self._engine()
        routes = await engine.store.list_providers(self.principal_id)
        return pb2.ListHarnessProvidersResponse(
            providers=[self._provider_message(route) for route in routes])

    @rpc_errors
    async def UpsertHarnessProvider(self, request: pb2.UpsertHarnessProviderRequest, context: grpc.aio.ServicerContext) -> pb2.UpsertHarnessProviderResponse:
        engine = self._engine()
        from suwon_engine import providers
        message = request.provider
        if not message.display_name or not message.api or not message.base_url:
            raise ValueError('A provider needs a name, a dialect and an endpoint')
        if not list(message.models):
            raise ValueError('A provider needs at least one model')
        if message.api not in providers.SUPPORTED_APIS:
            raise ValueError('Unsupported wire dialect')
        route = providers.ProviderRoute(
            provider_id=request.provider_id or '',
            display_name=message.display_name,
            api=message.api,
            base_url=message.base_url,
            models=list(message.models),
            credential_ref=message.credential_ref or None)
        now = int(time.time() * 1000)
        if request.provider_id:
            existing = await engine.store.get_provider(request.provider_id)
            if existing is None:
                raise KeyError('Unknown provider')
            await engine.store.update_provider(request.provider_id, route, now)
            provider_id = request.provider_id
        else:
            provider_id = await engine.store.create_provider(
                self.principal_id, route, now, template_key=message.template_key or message.display_name)
        stored = await engine.store.get_provider(provider_id)
        return pb2.UpsertHarnessProviderResponse(provider=self._provider_message(stored))

    @rpc_errors
    async def DeleteHarnessProvider(self, request: pb2.DeleteHarnessProviderRequest, context: grpc.aio.ServicerContext) -> pb2.DeleteHarnessProviderResponse:
        engine = self._engine()
        in_use = await self.db.fetch_one(
            'SELECT id FROM harness_agents WHERE provider_id=?', (request.provider_id,))
        if in_use:
            raise ValueError('A Harness agent still uses this provider')
        try:
            await engine.store.delete_provider(request.provider_id)
        except sqlite3.IntegrityError as error:
            raise ValueError('A Harness agent still uses this provider') from error
        return pb2.DeleteHarnessProviderResponse(deleted=True)

    @rpc_errors
    async def ListHarnessAgents(self, request: pb2.ListHarnessAgentsRequest, context: grpc.aio.ServicerContext) -> pb2.ListHarnessAgentsResponse:
        engine = self._engine()
        agents = await engine.store.list_agents(self.principal_id)
        return pb2.ListHarnessAgentsResponse(
            agents=[self._agent_message(agent) for agent in agents],
            default_workspace_path=engine.default_workspace.as_posix())

    @rpc_errors
    async def UpsertHarnessAgent(self, request: pb2.UpsertHarnessAgentRequest, context: grpc.aio.ServicerContext) -> pb2.UpsertHarnessAgentResponse:
        engine = self._engine()
        message = request.agent
        if not message.display_name or not message.provider_id or not message.model_id:
            raise ValueError('A Harness agent needs a name, a provider and a model')
        if not message.workspace_path:
            raise ValueError('A Harness agent needs a workspace')
        if message.approval_policy and message.approval_policy not in ('never', 'ask', 'always'):
            raise ValueError('Unsupported approval policy')
        values = {
            'display_name': message.display_name,
            'provider_id': message.provider_id,
            'model_id': message.model_id,
            'workspace_path': message.workspace_path,
            'instructions': message.instructions,
            'skills': list(message.skills),
            'tool_allowlist': list(message.tool_allowlist),
            'approval_policy': message.approval_policy or 'ask',
            'enabled': message.enabled if message.HasField('enabled') else True,
        }
        now = int(time.time() * 1000)
        if request.agent_id:
            existing = await engine.store.get_agent(request.agent_id)
            if existing is None or existing['owner_id'] != self.principal_id:
                raise KeyError('Unknown Harness agent')
            if request.agent_id.startswith(SOLO_AGENT_PREFIX):
                raise ValueError('Standalone model profiles are managed by the Harness')
            await engine.store.update_agent(request.agent_id, values, now)
            agent_id = request.agent_id
        else:
            agent_id = await engine.store.create_agent(self.principal_id, values, now)
        stored = await engine.store.get_agent(agent_id)
        return pb2.UpsertHarnessAgentResponse(agent=self._agent_message(stored))

    @rpc_errors
    async def DeleteHarnessAgent(self, request: pb2.DeleteHarnessAgentRequest, context: grpc.aio.ServicerContext) -> pb2.DeleteHarnessAgentResponse:
        self._engine()
        if request.agent_id.startswith(SOLO_AGENT_PREFIX):
            raise ValueError('Standalone model profiles are managed by the Harness')
        await self.db.execute_write('DELETE FROM harness_agents WHERE id=? AND owner_id=?',
                                    (request.agent_id, self.principal_id))
        return pb2.DeleteHarnessAgentResponse(deleted=True)

    @rpc_errors
    async def StartHarnessRun(self, request: pb2.StartHarnessRunRequest, context: grpc.aio.ServicerContext) -> pb2.StartHarnessRunResponse:
        engine = self._engine()
        agent_id = request.agent_id
        if request.HasField('launch'):
            if agent_id or request.resume or request.session_id or request.room_id or request.parent_message_id:
                raise ValueError('A configured model can only start a new standalone session')
            launch = request.launch
            if not launch.provider_id or not launch.model_id or not request.prompt.strip():
                raise ValueError('Choose a model and enter a message')
            workspace = Path(launch.workspace_path) if launch.workspace_path else engine.default_workspace
            if not workspace.is_absolute() or not workspace.is_dir():
                raise ValueError('Choose an existing workspace folder')
            agent_id = await engine.store.resolve_solo_agent(
                self.principal_id, launch.provider_id, launch.model_id,
                workspace.resolve().as_posix(), int(time.time() * 1000))
        if request.room_id:
            await self.db.require_member(request.room_id, self.principal_id, write=True)
        run_id = await engine.start_run(
            self.principal_id, agent_id, request.prompt,
            scope='ROOM' if request.room_id else 'STANDALONE',
            room_id=request.room_id or None,
            parent_message_id=request.parent_message_id or None,
            resume=request.resume, session_id=request.session_id or None)
        run = await engine.store.get_run(run_id)
        session = await engine.store.get_session(run['session_id'])
        agent = await engine.store.get_agent(run['agent_id'])
        return pb2.StartHarnessRunResponse(
            run=self._run_message(run, session['engine_session_id'] if session else ''),
            agent=self._agent_message(agent) if agent else None)

    @rpc_errors
    async def GetHarnessRun(self, request: pb2.GetHarnessRunRequest, context: grpc.aio.ServicerContext) -> pb2.GetHarnessRunResponse:
        engine = self._engine()
        run = await engine.store.get_run(request.run_id)
        if run is None or run['owner_id'] != self.principal_id:
            raise KeyError('Unknown run')
        session = await engine.store.get_session(run['session_id'])
        return pb2.GetHarnessRunResponse(
            run=self._run_message(run, session['engine_session_id'] if session else ''))

    @rpc_errors
    async def ListHarnessRuns(self, request: pb2.ListHarnessRunsRequest, context: grpc.aio.ServicerContext) -> pb2.ListHarnessRunsResponse:
        engine = self._engine()
        runs = await engine.store.list_runs(self.principal_id,
                                            agent_id=request.agent_id or None,
                                            room_id=request.room_id or None)
        return pb2.ListHarnessRunsResponse(runs=[self._run_message(run) for run in runs])

    @rpc_errors
    async def StopHarnessRun(self, request: pb2.StopHarnessRunRequest, context: grpc.aio.ServicerContext) -> pb2.StopHarnessRunResponse:
        engine = self._engine()
        target = await engine.store.get_run(request.run_id)
        if target is None or target['owner_id'] != self.principal_id:
            raise KeyError('Unknown run')
        run = await engine.stop_run(request.run_id)
        if run is None:
            raise KeyError('Unknown run')
        return pb2.StopHarnessRunResponse(run=self._run_message(run))

    @rpc_errors
    async def IngestMedia(self, request_iterator, context: grpc.aio.ServicerContext) -> pb2.IngestMediaResponse:
        async with self.storage.upload_slot():
            metadata = None
            upload = self.storage.new_upload()
            started = time.monotonic()
            try:
                iterator = request_iterator.__aiter__()
                while True:
                    remaining = 30-(time.monotonic()-started)
                    if remaining<=0:
                        raise ValueError("Upload timed out")
                    try:
                        chunk = await asyncio.wait_for(iterator.__anext__(),remaining)
                    except StopAsyncIteration:
                        break
                    which = chunk.WhichOneof("payload")
                    if which == "metadata" and metadata is None and upload.size == 0:
                        metadata = chunk.metadata
                        if not 0<metadata.expected_byte_size<=self.storage.MAX_BYTES or len(metadata.display_filename)>255 or metadata.media_kind not in range(1,6):
                            raise ValueError("Invalid upload metadata")
                    elif which == "data" and metadata is not None:
                        await asyncio.to_thread(upload.write,chunk.data)
                    else:
                        raise ValueError("Metadata must be first and unique")
                if metadata is None or upload.size!=metadata.expected_byte_size:
                    raise ValueError("Upload size mismatch")
                result = await asyncio.to_thread(upload.commit,metadata.mime_type,metadata.display_filename)
                now = int(time.time()*1000)
                await self.db.execute_write("""INSERT INTO media_blobs(sha256,rel_path,mime_type,byte_size,created_at_ms,last_accessed_at_ms)
                    VALUES(?,?,?,?,?,?) ON CONFLICT(sha256) DO UPDATE SET last_accessed_at_ms=excluded.last_accessed_at_ms""",
                    (result["sha256"],result["rel_path"],result["mime_type"],result["byte_size"],now,now))
                return pb2.IngestMediaResponse(media_ref=pb2.MediaRef(**result))
            finally:
                await asyncio.to_thread(upload.close)
