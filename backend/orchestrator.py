"""Bounded room orchestration. Privileged tools stay disabled until isolated."""
import asyncio
import hashlib
import hmac
import json
import time
import uuid
from security import calculate
import chat_system_pb2 as pb2

# Risk belongs to the server, never to a requesting agent.
TOOLS = {"calc": pb2.TOOL_RISK_TIER_0_READ_SAFE,
         "system_status": pb2.TOOL_RISK_TIER_0_READ_SAFE}

class ToolSandbox:
    def __init__(self, db, storage):
        self.db, self.storage = db, storage

    async def execute_tool(self, tool_name, args, trace_id):
        if tool_name == "calc":
            return {"success": True, "result": calculate(args["expr"])}
        if tool_name == "system_status":
            import psutil
            def read_status():
                return {"cpu_percent": psutil.cpu_percent(interval=None),
                        "ram_used_bytes": psutil.virtual_memory().used}
            return {"success": True, "result": await asyncio.to_thread(read_status)}
        raise PermissionError("Tool is disabled: no isolated execution implementation")

class MultiAgentOrchestrator:
    def __init__(self, db, storage):
        self.db, self.storage = db, storage
        self.sandbox = ToolSandbox(db, storage)
        self.subscribers = {}  # queue -> authorized room subscriptions
        self.pending_approvals = {}
        self.tasks = {}  # room -> active turn
        self.call_tasks = {}
        self.stopping = set()
        self.admission = asyncio.Lock()
        self.shutdown = False

    def subscribe(self):
        if len(self.subscribers) >= 16:
            raise ValueError("Too many subscriptions")
        q = asyncio.Queue(maxsize=128)
        self.subscribers[q] = set()
        return q

    def unsubscribe(self, q):
        self.subscribers.pop(q, None)

    async def broadcast_event(self, event):
        kind = event.WhichOneof("event")
        room_id = getattr(getattr(event, kind), "room_id", "") if kind else ""
        for q, rooms in list(self.subscribers.items()):
            if room_id not in rooms:
                continue
            try:
                q.put_nowait(event)
            except asyncio.QueueFull:
                self.unsubscribe(q)
                while not q.empty():
                    q.get_nowait()
                q.put_nowait(None)  # terminate; client resumes from durable history

    async def handle_human_message(self, cmd, trace_id, principal_id):
        await self.db.require_member(cmd.room_id, principal_id, write=True)
        if not cmd.client_nonce or len(cmd.client_nonce) > 128:
            raise ValueError("A bounded client nonce is required")
        if not cmd.content_text.strip() or len(cmd.content_text.encode()) > 65536:
            raise ValueError("Message must contain 1–65536 bytes")
        async with self.admission:
            if self.shutdown or cmd.room_id in self.stopping or cmd.room_id in self.tasks or len(self.tasks) >= 8:
                raise ValueError("Room is busy or stopped")
            saved = await self.db.insert_message(cmd.room_id, principal_id, "HUMAN", cmd.content_text,
                                                 trace_id, nonce=cmd.client_nonce)
            if saved is None:
                return
            mid, seq, now = saved
            await self.broadcast_event(pb2.ServerStreamEvent(trace_id=trace_id, server_timestamp_ms=now,
                message_created=pb2.MessageRecord(id=mid,room_id=cmd.room_id,room_seq=seq,
                    sender_id=principal_id,sender_type=pb2.PRINCIPAL_TYPE_HUMAN,
                    message_kind=pb2.MESSAGE_KIND_TEXT,status=pb2.MESSAGE_STATUS_COMPLETED,
                    content_text=cmd.content_text,trace_id=trace_id,created_at_ms=now,updated_at_ms=now)))
            task = asyncio.create_task(self._turn(cmd, trace_id))
            self.tasks[cmd.room_id] = task
            task.add_done_callback(lambda t: self.tasks.pop(cmd.room_id, None))

    async def _turn(self, cmd, trace_id):
        mid = None
        try:
            ai = await self.db.fetch_one("""SELECT p.* FROM participants p JOIN room_participants rp
                ON rp.participant_id=p.id WHERE rp.room_id=? AND p.principal_type='PRIMARY_AI'
                AND p.is_active=1 ORDER BY p.id LIMIT 1""", (cmd.room_id,))
            if not ai:
                return
            mid, seq, now = await self.db.insert_message(cmd.room_id, ai["id"], "PRIMARY_AI", "", trace_id, "STREAMING")
            await self.broadcast_event(pb2.ServerStreamEvent(trace_id=trace_id,
                message_created=pb2.MessageRecord(id=mid,room_id=cmd.room_id,room_seq=seq,
                    sender_id=ai["id"],sender_type=pb2.PRINCIPAL_TYPE_PRIMARY_AI,
                    message_kind=pb2.MESSAGE_KIND_TEXT,status=pb2.MESSAGE_STATUS_STREAMING,
                    trace_id=trace_id,created_at_ms=now,updated_at_ms=now)))
            prompt = cmd.content_text.strip()
            if prompt.lower().startswith("calculate "):
                result = await self.dispatch_tool_call(cmd.room_id,mid,ai["id"],"calc",TOOLS["calc"],
                                                       {"expr":prompt[10:].strip()},trace_id)
                content = json.dumps(result, ensure_ascii=False)
            else:
                content = "Local demo orchestrator: use a connected provider for AI responses. Arithmetic is available with 'calculate <expression>'."
            changed = await self.db.execute_write("""UPDATE messages SET content_text=?, status='COMPLETED',
                updated_at_ms=? WHERE id=? AND status='STREAMING'""", (content,int(time.time()*1000),mid))
            if changed:
                await self.broadcast_event(pb2.ServerStreamEvent(trace_id=trace_id,
                    message_finalized=pb2.MessageRecord(id=mid,room_id=cmd.room_id,room_seq=seq,
                        sender_id=ai["id"],sender_type=pb2.PRINCIPAL_TYPE_PRIMARY_AI,
                        message_kind=pb2.MESSAGE_KIND_TEXT,status=pb2.MESSAGE_STATUS_COMPLETED,
                        content_text=content,trace_id=trace_id,created_at_ms=now,updated_at_ms=int(time.time()*1000))))
        except asyncio.CancelledError:
            if mid:
                await self.db.execute_write("UPDATE messages SET status='INTERRUPTED' WHERE id=? AND status='STREAMING'", (mid,))
            raise
        except Exception:
            if mid:
                await self.db.execute_write("UPDATE messages SET status='FAILED' WHERE id=? AND status='STREAMING'", (mid,))

    async def dispatch_tool_call(self, room_id, message_id, caller_id, tool_name, risk_tier, args, trace_id):
        if tool_name not in TOOLS:
            raise PermissionError("Tool is disabled")
        risk_tier = TOOLS[tool_name]
        member = await self.db.require_member(room_id, caller_id, write=True)
        caller = await self.db.fetch_one("SELECT tool_allowlist_json FROM participants WHERE id=?", (caller_id,))
        if not member["can_invoke_tools"] or tool_name not in json.loads(caller["tool_allowlist_json"]):
            raise PermissionError("Tool capability denied")
        if not isinstance(args, dict) or (tool_name == "calc" and set(args) != {"expr"}) or (tool_name == "system_status" and args):
            raise ValueError("Invalid tool arguments")
        if tool_name == "calc":
            calculate(args["expr"])  # validate the entire bounded expression before recording
        args_str = json.dumps(args,sort_keys=True,separators=(",",":"),allow_nan=False)
        args_sha = hashlib.sha256(args_str.encode()).hexdigest()
        call_id, now = str(uuid.uuid4()), int(time.time()*1000)
        state = "RUNNING" if risk_tier == pb2.TOOL_RISK_TIER_0_READ_SAFE else "AWAITING_HUMAN_APPROVAL"
        risk = {1:"TIER_0_READ_SAFE",2:"TIER_1_MUTATING",3:"TIER_2_PRIVILEGED"}[risk_tier]
        async def reserve(conn):
            async with conn.execute("SELECT max_tool_calls_per_turn FROM rooms WHERE id=?", (room_id,)) as c:
                budget = (await c.fetchone())[0]
            async with conn.execute("SELECT COUNT(*) FROM tool_calls WHERE message_id=?", (message_id,)) as c:
                count = (await c.fetchone())[0]
            async with conn.execute("SELECT 1 FROM messages WHERE id=? AND room_id=? AND sender_id=? AND status='STREAMING'", (message_id,room_id,caller_id)) as c:
                valid = await c.fetchone()
            if not valid or count >= budget or self.shutdown or room_id in self.stopping:
                raise PermissionError("Tool budget exhausted or turn inactive")
            await conn.execute("""INSERT INTO tool_calls
                (id,room_id,message_id,caller_id,tool_name,risk_tier,state,args_json,args_sha256,trace_id,requested_at_ms)
                VALUES(?,?,?,?,?,?,?,?,?,?,?)""", (call_id,room_id,message_id,caller_id,tool_name,risk,state,args_str,args_sha,trace_id,now))
        await self.db.execute_write(reserve)
        self.call_tasks[call_id] = (room_id, asyncio.current_task())
        evt = asyncio.Event()
        if state == "AWAITING_HUMAN_APPROVAL":
            self.pending_approvals[call_id] = evt
        try:
            await self._emit_call(call_id)
            if state == "AWAITING_HUMAN_APPROVAL":
                await asyncio.wait_for(evt.wait(),120)
                async def claim(conn):
                    cur = await conn.execute("""UPDATE tool_calls SET state='RUNNING',started_at_ms=?
                        WHERE id=? AND state='VALIDATED' AND args_sha256=? AND EXISTS
                        (SELECT 1 FROM tool_approvals a WHERE a.tool_call_id=tool_calls.id
                         AND a.args_sha256=tool_calls.args_sha256 AND a.decision='APPROVED')""",
                        (int(time.time()*1000),call_id,args_sha))
                    return cur.rowcount
                if not await self.db.execute_write(claim):
                    return {"success":False,"error":"Tool was not approved"}
            result = await asyncio.wait_for(self.sandbox.execute_tool(tool_name,json.loads(args_str),trace_id),30)
            await self.db.execute_write("""UPDATE tool_calls SET state=?,output_json=?,finished_at_ms=?
                WHERE id=? AND state='RUNNING'""", ("COMPLETED" if result.get("success") else "FAILED",
                    json.dumps(result),int(time.time()*1000),call_id))
            return result
        except (asyncio.TimeoutError, asyncio.CancelledError) as exc:
            await self.db.execute_write("""UPDATE tool_calls SET state=?,finished_at_ms=? WHERE id=?
                AND state IN ('RUNNING','VALIDATED','AWAITING_HUMAN_APPROVAL')""",
                ("CANCELLED" if isinstance(exc,asyncio.CancelledError) else "TIMED_OUT",int(time.time()*1000),call_id))
            raise
        except Exception:
            await self.db.execute_write("UPDATE tool_calls SET state='FAILED' WHERE id=? AND state='RUNNING'", (call_id,))
            raise
        finally:
            self.pending_approvals.pop(call_id,None)
            self.call_tasks.pop(call_id,None)
            await self._emit_call(call_id)

    async def _emit_call(self, call_id):
        row = await self.db.fetch_one("SELECT * FROM tool_calls WHERE id=?", (call_id,))
        record = pb2.ToolCallRecord(id=row["id"],room_id=row["room_id"],message_id=row["message_id"],
            caller_id=row["caller_id"],tool_name=row["tool_name"],args_json=row["args_json"],args_sha256=row["args_sha256"],
            risk_tier={"TIER_0_READ_SAFE":1,"TIER_1_MUTATING":2,"TIER_2_PRIVILEGED":3}[row["risk_tier"]],
            state=getattr(pb2,"TOOL_CALL_STATE_"+row["state"]),output_json=row["output_json"] or "",trace_id=row["trace_id"])
        await self.broadcast_event(pb2.ServerStreamEvent(tool_call_updated=record,server_timestamp_ms=int(time.time()*1000)))
        return record

    async def submit_tool_approval(self, req, principal_id):
        row = await self.db.fetch_one("SELECT * FROM tool_calls WHERE id=?", (req.tool_call_id,))
        if not row:
            raise ValueError("Tool call not found")
        await self.db.require_member(row["room_id"],principal_id,write=True)
        human = await self.db.fetch_one("SELECT 1 FROM participants WHERE id=? AND principal_type='HUMAN' AND is_active=1", (principal_id,))
        if not human:
            raise PermissionError("Only a human may approve tools")
        if req.decision not in (pb2.APPROVAL_DECISION_APPROVED,pb2.APPROVAL_DECISION_DENIED) or len(req.reason)>1024:
            raise ValueError("Invalid approval decision")
        async def decide(conn):
            if not hmac.compare_digest(row["args_sha256"],req.args_sha256):
                raise ValueError("Arguments changed")
            state = "VALIDATED" if req.decision == pb2.APPROVAL_DECISION_APPROVED else "DENIED"
            cur = await conn.execute("UPDATE tool_calls SET state=? WHERE id=? AND state='AWAITING_HUMAN_APPROVAL' AND args_sha256=?",
                                     (state,req.tool_call_id,req.args_sha256))
            if cur.rowcount != 1:
                raise ValueError("Approval expired or already decided")
            await conn.execute("INSERT INTO tool_approvals VALUES(?,?,?,?,?,?,?)",
                (str(uuid.uuid4()),req.tool_call_id,req.args_sha256,principal_id,
                 "APPROVED" if state=="VALIDATED" else "DENIED",req.reason,int(time.time()*1000)))
        await self.db.execute_write(decide)
        if req.tool_call_id in self.pending_approvals:
            self.pending_approvals[req.tool_call_id].set()
        return pb2.SubmitToolApprovalResponse(updated_tool_call=await self._emit_call(req.tool_call_id))

    async def stop(self, room_id=None, permanent=False):
        async with self.admission:
            if permanent:
                self.shutdown = True
            rooms = {room_id} if room_id else set(self.tasks) | {r for r,t in self.call_tasks.values()}
            self.stopping.update(rooms)
            tasks = {t for r,t in self.tasks.items() if r in rooms}
            tasks.update(t for r,t in self.call_tasks.values() if r in rooms)
            calls = sum(r in rooms for r,t in self.call_tasks.values())
            for task in tasks:
                task.cancel()
        await asyncio.gather(*tasks,return_exceptions=True)
        for room in rooms:
            await self.db.execute_write("UPDATE messages SET status='INTERRUPTED' WHERE room_id=? AND status='STREAMING'",(room,))
            await self.db.execute_write("UPDATE tool_calls SET state='CANCELLED' WHERE room_id=? AND state IN ('REQUESTED','VALIDATED','AWAITING_HUMAN_APPROVAL','RUNNING')",(room,))
        self.stopping.difference_update(rooms)
        return len(tasks), calls
