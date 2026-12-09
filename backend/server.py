"""
Global Chat & Tool-Call System — gRPC Server Implementation
Governed by: Agents/global_chat_tool_call_grpc_contract.md & production_architecture_operations_guide.md
"""

import os
import sys
import time
import json
import uuid
import asyncio
import grpc
from functools import wraps

import chat_system_pb2 as pb2
import chat_system_pb2_grpc as pb2_grpc
from db import DatabaseManager
from storage import BlobStoreManager
from orchestrator import MultiAgentOrchestrator

def rpc_errors(fn):
    @wraps(fn)
    async def wrapped(self, request, context):
        try:
            return await fn(self, request, context)
        except PermissionError:
            await context.abort(grpc.StatusCode.PERMISSION_DENIED, "Access denied")
        except (ValueError, KeyError, TypeError):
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
                await self.db.execute_write("UPDATE collaboration_deliveries SET state='cancelled',lease_token=NULL WHERE state IN ('pending','claimed') AND message_id IN (SELECT id FROM messages WHERE room_id=?)",(request.room_id,))
            streams,calls = await self.orchestrator.stop(request.room_id)
        else:
            rooms = await self.db.fetch_all("SELECT room_id FROM room_participants WHERE participant_id=? AND room_role!='OBSERVER'",(self.principal_id,))
            streams,calls = 0,0
            for room in rooms:
                if self.collaboration:
                    await self.db.execute_write("UPDATE collaboration_deliveries SET state='cancelled',lease_token=NULL WHERE state IN ('pending','claimed') AND message_id IN (SELECT id FROM messages WHERE room_id=?)",(room['room_id'],))
                a,b = await self.orchestrator.stop(room["room_id"])
                streams,calls = streams+a,calls+b
        return pb2.EmergencyStopAllResponse(cancelled_streams=streams,terminated_tool_calls=calls)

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
