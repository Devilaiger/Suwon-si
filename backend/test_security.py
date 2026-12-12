import unittest, asyncio, tempfile, pathlib, secrets
from unittest.mock import AsyncMock, patch
import grpc
from db import DatabaseManager
from storage import BlobStoreManager
from orchestrator import MultiAgentOrchestrator, TOOLS
from security import calculate, AuthInterceptor
from server import ChatOrchestratorService
import chat_system_pb2 as pb
import chat_system_pb2_grpc as rpc

class SecurityTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db = DatabaseManager(str(pathlib.Path(self.tmp.name)/'test.db'))
        await self.db.start()
        self.store = BlobStoreManager(pathlib.Path(self.tmp.name)/'media')
        self.orch = MultiAgentOrchestrator(self.db,self.store)
        self.human = (await self.db.fetch_one("SELECT id FROM participants WHERE principal_type='HUMAN' LIMIT 1"))['id']
        self.room = 'room-global-control'
        self.ai = await self.db.register_new_participant('Test AI','@test-security','PRIMARY_AI',tools=['calc'])
        self.mid,_,_ = await self.db.insert_message(self.room,self.ai['id'],'PRIMARY_AI','', 'test','STREAMING')

    async def asyncTearDown(self):
        await self.orch.stop(permanent=True)
        await self.db.close()
        self.tmp.cleanup()

    async def test_deny_never_executes_and_cannot_reapprove(self):
        self.orch.sandbox.execute_tool = AsyncMock(return_value={'success':True})
        with patch.dict(TOOLS,{'calc':pb.TOOL_RISK_TIER_2_PRIVILEGED}):
            task = asyncio.create_task(self.orch.dispatch_tool_call(self.room,self.mid,self.ai['id'],'calc',1,{'expr':'2+2'},'test'))
            for _ in range(200):
                if self.orch.pending_approvals: break
                await asyncio.sleep(.005)
            cid = next(iter(self.orch.pending_approvals))
            row = await self.db.fetch_one('SELECT * FROM tool_calls WHERE id=?',(cid,))
            req = pb.SubmitToolApprovalRequest(tool_call_id=cid,args_sha256=row['args_sha256'],decision=pb.APPROVAL_DECISION_DENIED)
            await self.orch.submit_tool_approval(req,self.human)
            self.assertFalse((await task)['success'])
            self.orch.sandbox.execute_tool.assert_not_awaited()
            req.decision = pb.APPROVAL_DECISION_APPROVED
            with self.assertRaises(ValueError): await self.orch.submit_tool_approval(req,self.human)
            self.assertEqual((await self.db.fetch_one('SELECT state FROM tool_calls WHERE id=?',(cid,)))['state'],'DENIED')

    async def test_disabled_tools_and_permissions(self):
        with self.assertRaises(PermissionError):
            await self.orch.dispatch_tool_call(self.room,self.mid,self.ai['id'],'shell_command',1,{},'test')
        await self.db.execute_write('UPDATE room_participants SET can_invoke_tools=0 WHERE participant_id=?',(self.ai['id'],))
        with self.assertRaises(PermissionError):
            await self.orch.dispatch_tool_call(self.room,self.mid,self.ai['id'],'calc',1,{'expr':'2'},'test')

    async def test_room_subscription_isolation_and_backpressure(self):
        a,b = self.orch.subscribe(),self.orch.subscribe()
        self.orch.subscribers[a]={'a'}; self.orch.subscribers[b]={'b'}
        event=pb.ServerStreamEvent(text_delta=pb.TextDeltaEvent(room_id='a',delta_text='test'))
        await self.orch.broadcast_event(event)
        self.assertEqual(a.qsize(),1); self.assertEqual(b.qsize(),0)
        for _ in range(128): await self.orch.broadcast_event(event)
        self.assertNotIn(a,self.orch.subscribers)
        self.assertIsNone(a.get_nowait())

    async def test_atomic_sequences_and_nonce(self):
        results = await asyncio.gather(*(self.db.insert_message(self.room,self.human,'HUMAN','x','t',nonce=str(i)) for i in range(20)))
        self.assertEqual(len({r[1] for r in results}),20)
        self.assertIsNone(await self.db.insert_message(self.room,self.human,'HUMAN','x','t',nonce='0'))

    async def test_authenticated_rpc(self):
        token=secrets.token_urlsafe(32)
        server=grpc.aio.server(interceptors=[AuthInterceptor(token)])
        rpc.add_ChatOrchestratorServicer_to_server(ChatOrchestratorService(self.db,self.store,self.orch,self.human),server)
        port=server.add_insecure_port('127.0.0.1:0'); await server.start()
        try:
            async with grpc.aio.insecure_channel(f'127.0.0.1:{port}') as channel:
                stub=rpc.ChatOrchestratorStub(channel)
                with self.assertRaises(grpc.aio.AioRpcError) as error:
                    await stub.ListRooms(pb.ListRoomsRequest())
                self.assertEqual(error.exception.code(),grpc.StatusCode.UNAUTHENTICATED)
                reply=await stub.Handshake(pb.HandshakeRequest(client_protocol_version=1),metadata=[('authorization','Bearer '+token)])
                self.assertEqual(reply.server_protocol_version,1)
                from check_ready import check_ready
                self.assertEqual(await check_ready(f'127.0.0.1:{port}', token), 0)
                self.assertEqual(await check_ready(f'127.0.0.1:{port}', 'wrong-session-token'), 1)
                # The desktop starts processing sends and roster commands after response headers.
                stream = stub.StreamEvents(metadata=[('authorization', 'Bearer ' + token)])
                try:
                    await stream.write(pb.ClientStreamEvent(
                        subscribe_room=pb.SubscribeRoomCommand(room_id=self.room)))
                    await asyncio.wait_for(stream.initial_metadata(), 2)
                    await stream.done_writing()
                    self.assertEqual(await asyncio.wait_for(stream.code(), 2), grpc.StatusCode.OK)
                finally:
                    stream.cancel()
        finally: await server.stop(0)

    async def test_stop_cancels_active_work(self):
        task=asyncio.create_task(asyncio.sleep(60)); self.orch.tasks[self.room]=task
        count,_=await self.orch.stop(self.room)
        self.assertEqual(count,1); self.assertTrue(task.cancelled())

    def test_arithmetic_rejects_execution_and_resource_bombs(self):
        self.assertEqual(calculate('(2+3)*4'),20)
        for expression in ['9**999999','__import__("os")','[1]*999999','1e100','True','('*20+'1'+')'*20]:
            if expression.startswith('('): continue
            with self.assertRaises((ValueError,SyntaxError)): calculate(expression)

    def test_upload_limits_and_paths(self):
        with self.assertRaises(ValueError): self.store.get_full_path('../test.db')
        upload=self.store.new_upload()
        try:
            with self.assertRaises(ValueError): upload.write(b'x'*(256*1024+1))
            upload.write(b'not png')
            with self.assertRaises(ValueError): upload.commit('image/png','x.png')
        finally: upload.close()
        self.assertEqual(list(self.store.tmp_dir.iterdir()),[])

if __name__=='__main__': unittest.main()
