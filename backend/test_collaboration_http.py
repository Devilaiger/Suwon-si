import asyncio
import json
import os
import secrets
import socket
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import httpx
import uvicorn
from mcp import ClientSession
from mcp import StdioServerParameters
from mcp.client.stdio import stdio_client
from mcp.client.streamable_http import streamablehttp_client
from collaboration import Collaboration
from collaboration_http import create_app
from db import DatabaseManager

class TransportTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.db=DatabaseManager(str(Path(self.tmp.name)/'chat.db'));await self.db.start()
        self.chat=Collaboration(self.db);await self.chat.start()
        self.owner=(await self.db.fetch_one("SELECT id FROM participants WHERE handle='@user'"))['id']
        self.owner_token=secrets.token_urlsafe(32)
        inv=await self.chat.invite(self.owner,'room-global-control',principal_type='EXTERNAL_AGENT')
        self.agent=await self.chat.redeem(inv['invite_token'],'MCP agent')
        self.app=create_app(self.chat,self.owner,self.owner_token)

    async def asyncTearDown(self):
        await self.db.close();self.tmp.cleanup()

    async def test_http_identity_and_invite(self):
        async with httpx.AsyncClient(transport=httpx.ASGITransport(app=self.app),base_url='http://127.0.0.1') as c:
            self.assertEqual((await c.post('/api/list_rooms',json={})).status_code,403)
            headers={'Authorization':'Bearer '+self.agent['token']}
            r=await c.post('/api/send_message',headers=headers,json={'room_id':'room-global-control','text':'hello','nonce':'test','recipients':[],'sender_id':self.owner})
            self.assertEqual(r.status_code,200,r.text)
            row=await self.db.fetch_one('SELECT sender_id,sender_type FROM messages WHERE id=?',(r.json()['message_id'],))
            self.assertEqual(row['sender_id'],self.agent['participant_id']);self.assertEqual(row['sender_type'],'EXTERNAL_AGENT')
            with patch.dict(os.environ,{'COMMON_PUBLIC_URL':'https://chat.example.test'}):
                r=await c.post('/api/create_invite',headers=headers,json={'room_id':'room-global-control'})
                self.assertEqual(r.status_code,403)
                r=await c.post('/api/create_invite',headers={'Authorization':'Bearer '+self.owner_token},json={'room_id':'room-global-control'})
                self.assertEqual(r.status_code,200,r.text)
                self.assertTrue(r.json()['join_url'].startswith('https://chat.example.test/#invite='))

    async def test_legacy_launch_room_local_to_web_handoff(self):
        room = 'room-global-control'
        local = await self.db.register_new_participant('LM Studio', '@lm-studio')
        grok = await self.db.register_new_participant('Grok', '@grok', provider_kind='GROK')
        root = await self.chat.send(self.owner, room, 'Start the review.', [], 'legacy-root')
        reply, _, _ = await self.db.insert_message(
            room, local['id'], 'EXTERNAL_AGENT', 'Please review this.\n\n@grok', 'legacy-reply')
        await self.db.execute_write('UPDATE messages SET parent_message_id=? WHERE id=?',
                                    (root['message_id'], reply))
        await self.db.execute_write("UPDATE rooms SET metadata_json=json_object('owner_id',?) WHERE id=?",
                                    (self.owner, room))
        await self.db.execute_write("UPDATE room_participants SET room_role='MEMBER' WHERE room_id=? AND participant_id=?",
                                    (room, self.owner))

        headers = {'Authorization': 'Bearer ' + self.owner_token}
        transport = httpx.ASGITransport(app=self.app)
        async with httpx.AsyncClient(transport=transport, base_url='http://127.0.0.1') as client:
            before = await client.post('/api/publish_local_reply', headers=headers, json={'message_id': reply})
            self.assertEqual(before.status_code, 403)
            await self.chat.start()
            routed = await client.post('/api/publish_local_reply', headers=headers, json={'message_id': reply})
            self.assertEqual(routed.status_code, 200, routed.text)
            self.assertEqual(routed.json()['recipient_ids'], [grok['id']])
            repeated = await client.post('/api/publish_local_reply', headers=headers, json={'message_id': reply})
            self.assertTrue(repeated.json()['duplicate'])
            poll = await client.post('/api/desktop_poll', headers=headers, json={
                'supported_ids': [grok['id']], 'leases': [], 'protocol': 2})
            work = poll.json()['work']
            self.assertEqual(work['message_id'], reply)
            self.assertEqual(work['recipient_id'], grok['id'])
            self.assertEqual(work['context']['parent_chain'][0]['id'], root['message_id'])
            self.assertEqual(await self.chat.inbox(self.agent['participant_id']), [])

    async def test_real_mcp_http_read_send_receive(self):
        await self.exercise_transport(False)

    async def test_desktop_connection_is_private_and_room_scoped(self):
        app = create_app(self.chat, self.owner, self.owner_token, bound_port=8765)
        async with httpx.AsyncClient(transport=httpx.ASGITransport(app=app), base_url='http://127.0.0.1') as c:
            payload = {'room_id':'room-global-control', 'client':'Codex'}
            for token in ('', self.agent['token']):
                response = await c.post('/api/create_agent_connection', headers={'Authorization':'Bearer '+token}, json=payload)
                self.assertEqual(response.status_code,403)
            headers = {'Authorization':'Bearer '+self.owner_token}
            response = await c.post('/api/create_agent_connection',headers=headers,json=payload)
            self.assertEqual(response.status_code,200,response.text)
            connection = response.json()
            self.assertEqual(connection['room_id'],payload['room_id'])
            self.assertEqual(connection['server_url'],'http://127.0.0.1:8765')
            self.assertNotEqual(connection['token'],self.owner_token)
            pid = await self.chat.authenticate(connection['token'])
            self.assertEqual(pid,connection['participant_id'])
            response = await c.post('/api/create_agent_connection',headers=headers,json={**payload,'client':[]})
            self.assertEqual(response.status_code,400)
        async with httpx.AsyncClient(transport=httpx.ASGITransport(app=app,client=('192.0.2.1',1234)),base_url='http://127.0.0.1') as c:
            response = await c.post('/api/create_agent_connection',headers=headers,json=payload)
            self.assertEqual(response.status_code,403)

    async def test_real_mcp_stdio(self):
        try:
            await self.exercise_transport(True)
        except PermissionError as error:
            if getattr(error,'winerror',None)==5:
                self.skipTest('Windows denied child-process pipe creation; stdio transport not validated here')
            raise

    @unittest.skipUnless(os.name == 'nt', 'automatic Codex setup uses Windows Credential Manager')
    async def test_automatic_codex_setup_preserves_identity_and_existing_servers(self):
        room = 'room-global-control'
        app = create_app(self.chat, self.owner, self.owner_token, bound_port=8765)
        saved, installs = {}, []
        other = {'name': 'other-user-server', 'transport': {'type': 'stdio', 'command': 'other.exe'}}
        servers = [other]

        async def codex(_executable, operation, *args, capture=False):
            if operation == 'list':
                self.assertTrue(capture)
                return json.dumps(servers)
            self.assertEqual(operation, 'add')
            name, separator, command, *arguments = args
            self.assertEqual(separator, '--')
            self.assertEqual(arguments[-2:], ['--credential', name])
            self.assertNotIn('--env', args)
            installs.append(name)
            servers.append({'name': name, 'enabled': True, 'transport': {
                'type': 'stdio', 'command': command, 'args': arguments,
            }})

        with (patch('local_mcp_setup.codex_executable', return_value=Path('codex.exe')),
              patch('local_mcp_setup.cli', side_effect=codex) as subprocess_call,
              patch('local_mcp_setup.verify_connection', return_value=True) as verify,
              patch('mcp_credentials.load', side_effect=saved.get),
              patch('mcp_credentials.save', side_effect=lambda name, url, token: saved.update(
                  {name: {'url': url, 'token': token}}))):
            async with httpx.AsyncClient(transport=httpx.ASGITransport(app=app), base_url='http://127.0.0.1') as client:
                path = '/api/connect_codex_mcp'
                response = await client.post(path, headers={'Authorization': 'Bearer ' + self.agent['token']},
                                             json={'room_id': room})
                self.assertEqual(response.status_code, 403)
                subprocess_call.assert_not_called()
                owner = {'Authorization': 'Bearer ' + self.owner_token}
                manual = await client.post('/api/create_agent_connection', headers=owner,
                                           json={'room_id': room, 'client': 'Codex'})
                self.assertEqual(manual.status_code, 200)
                first = await client.post(path, headers=owner, json={
                    'room_id': room, 'agent_token': manual.json()['token'],
                })
                self.assertEqual(first.status_code, 200, first.text)
                second = await client.post('/api/connect_local_mcp', headers=owner,
                                           json={'room_id': room, 'client': 'codex'})
                self.assertEqual(second.json(), first.json())
                self.assertIs(first.json()['verified'], True)
                self.assertEqual(verify.await_count, 2)
                self.assertEqual(first.json()['participant_id'], manual.json()['participant_id'])
                name = first.json()['server_name']
                self.assertEqual(installs, [name])
                self.assertEqual(servers[0], other)
                self.assertNotIn(saved[name]['token'], first.text)
                self.assertEqual(await self.chat.authenticate(saved[name]['token']), first.json()['participant_id'])
                servers[1]['transport']['command'] = 'someone-elses-server.exe'
                refused = await client.post(path, headers=owner, json={'room_id': room})
                self.assertEqual(refused.status_code, 400)
                self.assertEqual(installs, [name])

    @unittest.skipUnless(os.name == 'nt', 'local MCP reconnection is available on Windows')
    async def test_reconnect_existing_mcp_teammate_preserves_inbox_and_credentials(self):
        room = 'room-global-control'
        app = create_app(self.chat, self.owner, self.owner_token, bound_port=8765)
        owner = {'Authorization': 'Bearer ' + self.owner_token}
        pending = await self.chat.send(self.owner, room, 'Fixture message', [self.agent['participant_id']], 'resume-mcp')
        saved = {}
        with (patch('local_mcp_setup.configure_antigravity') as configure,
              patch('local_mcp_setup.verify_connection', return_value=True),
              patch('mcp_credentials.load', side_effect=saved.get),
              patch('mcp_credentials.save', side_effect=lambda name, url, token: saved.update(
                  {name: {'url': url, 'token': token}}))):
            async with httpx.AsyncClient(transport=httpx.ASGITransport(app=app), base_url='http://127.0.0.1') as client:
                endpoint = '/api/connect_local_mcp'
                payload = {'room_id': room, 'client': 'antigravity'}
                baseline = await client.post(endpoint, headers=owner, json=payload)
                self.assertEqual(baseline.status_code, 200, baseline.text)
                default_name = baseline.json()['server_name']
                original = saved[default_name].copy()
                payload['participant_id'] = self.agent['participant_id']
                denied = await client.post(endpoint, headers={'Authorization': 'Bearer ' + self.agent['token']},
                                           json=payload)
                self.assertEqual(denied.status_code, 403)
                response = await client.post(endpoint, headers=owner, json=payload)
                self.assertEqual(response.status_code, 200, response.text)
                identity = response.json()
                self.assertTrue(identity['reconnected'])
                self.assertEqual(identity['participant_id'], self.agent['participant_id'])
                self.assertNotEqual(identity['server_name'], default_name)
                self.assertEqual(saved[default_name], original)
                recovered = saved[identity['server_name']]['token']
                self.assertNotIn(recovered, response.text)
                self.assertEqual(await self.chat.authenticate(recovered), self.agent['participant_id'])
                self.assertEqual(await self.chat.authenticate(self.agent['token']), self.agent['participant_id'])
                self.assertEqual([row['message_id'] for row in await self.chat.inbox(self.agent['participant_id'])],
                                 [pending['message_id']])
                repeated = await client.post(endpoint, headers=owner, json=payload)
                self.assertEqual(repeated.json(), identity)
                self.assertEqual(saved[identity['server_name']]['token'], recovered)
                approved_calls = configure.call_count
                wrong_identity = await client.post(endpoint, headers=owner,
                                                   json={**payload, 'participant_id': self.owner})
                self.assertEqual(wrong_identity.status_code, 400)
                self.assertEqual(configure.call_count, approved_calls)
                await self.chat.revoke_agent(self.owner, room, self.agent['participant_id'])
                with self.assertRaises(PermissionError):
                    await self.chat.authenticate(recovered)
                refused = await client.post(endpoint, headers=owner, json=payload)
                self.assertEqual(refused.status_code, 403)

    @unittest.skipUnless(os.name == 'nt', 'automatic Antigravity setup uses Windows file replacement')
    async def test_antigravity_setup_adds_only_its_server(self):
        import ctypes
        from local_mcp_setup import configure_antigravity
        home = Path(self.tmp.name)
        config = home / '.gemini' / 'config' / 'mcp_config.json'
        args = ['-E', 'common_mcp.py', '--credential', 'common-antigravity-test']
        with patch('local_mcp_setup.Path.home', return_value=home):
            configure_antigravity('common-antigravity-test', 'python.exe', args)
            original = json.loads(config.read_bytes())
            self.assertEqual(original['mcpServers']['common-antigravity-test'],
                             {'command': 'python.exe', 'args': args})
            original['mcpServers']['other'] = {'command': 'other.exe', 'env': {'VALUE': 'saved'}}
            original['preferences'] = {'one': True}
            config.write_text(json.dumps(original), encoding='utf-8')
            try:
                configure_antigravity('common-antigravity-other-room', 'python.exe', args)
            except PermissionError as error:
                if getattr(error, 'winerror', None) == 5:
                    self.skipTest('Windows denied settings replacement in this environment')
                raise
            updated = json.loads(config.read_bytes())
            self.assertEqual(updated['preferences'], original['preferences'])
            self.assertEqual(updated['mcpServers']['other'], original['mcpServers']['other'])
            self.assertIn('common-antigravity-other-room', updated['mcpServers'])
            previous_bytes = config.read_bytes()
            with self.assertRaisesRegex(ValueError, 'already in use'):
                configure_antigravity('other', 'python.exe', args)
            self.assertEqual(config.read_bytes(), previous_bytes)

            def fail_after_moving_original(path, _replacement, backup, *_):
                os.rename(path, backup)
                ctypes.set_last_error(1177)
                return False

            with patch('local_mcp_setup.ctypes.WinDLL') as library:
                library.return_value.ReplaceFileW.side_effect = fail_after_moving_original
                with self.assertRaises(OSError):
                    configure_antigravity('common-antigravity-failed', 'python.exe', args)
            self.assertEqual(config.read_bytes(), previous_bytes)
            self.assertEqual(list(config.parent.iterdir()), [config])

    @unittest.skipUnless(os.name == 'nt', 'automatic VS Code setup uses Windows file replacement')
    async def test_vscode_setup_repairs_generated_entry_and_preserves_workspace_settings(self):
        from local_mcp_setup import SCRIPT, configure_vscode

        workspace = Path(self.tmp.name)
        name = 'common-vscode-0123456789abcdef'
        args = ['-E', str(SCRIPT), '--credential', name]
        config = workspace / '.vscode' / 'mcp.json'
        configure_vscode(name, sys.executable, args, workspace)
        expected = {'type': 'stdio', 'command': sys.executable, 'args': args}
        self.assertEqual(json.loads(config.read_bytes()), {'servers': {name: expected}})

        legacy = {'type': 'stdio', 'command': sys.executable, 'args': [str(SCRIPT)],
                  'env': {'COMMON_SERVER_URL': 'http://127.0.0.1:8765', 'COMMON_AGENT_TOKEN': 'invalid'}}
        other = {'type': 'http', 'url': 'https://example.invalid/mcp'}
        inputs = [{'type': 'promptString', 'id': 'other-input'}]
        original = {'servers': {'common-copilot': legacy, 'unrelated': other}, 'inputs': inputs}
        config.write_text(json.dumps(original), encoding='utf-8')
        configure_vscode(name, sys.executable, args, workspace)
        self.assertEqual(json.loads(config.read_bytes()), {'servers': {name: expected, 'unrelated': other},
                                                          'inputs': inputs})

        legacy['env']['COMMON_AGENT_TOKEN'] = secrets.token_urlsafe(32)
        config.write_text(json.dumps(original), encoding='utf-8')
        configure_vscode(name, sys.executable, args, workspace)
        self.assertEqual(json.loads(config.read_bytes()), {'servers': {**original['servers'], name: expected},
                                                          'inputs': inputs})

    async def exercise_transport(self,stdio):
        sock=socket.socket();sock.bind(('127.0.0.1',0));sock.listen(32)
        port=sock.getsockname()[1]
        app_with_port=create_app(self.chat,self.owner,self.owner_token,bound_port=port)
        server=uvicorn.Server(uvicorn.Config(app_with_port,log_level='error',access_log=False))
        task=asyncio.create_task(server.serve(sockets=[sock]))
        try:
            for _ in range(100):
                if server.started: break
                await asyncio.sleep(.02)
            async with streamablehttp_client(f'http://127.0.0.1:{port}/mcp/',headers={'Authorization':'Bearer '+self.agent['token']}) as (read,write,_):
                async with ClientSession(read,write) as client:
                    await client.initialize()
                    tools=await client.list_tools()
                    self.assertIn('chat_send_message',[t.name for t in tools.tools])
                    result=await client.call_tool('chat_list_members',{'room_id':'room-global-control'})
                    self.assertFalse(result.isError,result)
                    result=await client.call_tool('chat_send_message',{'room_id':'room-global-control','text':'MCP reply','recipients':[],'nonce':'mcp-real'})
                    self.assertFalse(result.isError,result)
                    result=await client.call_tool('chat_read_messages',{'room_id':'room-global-control'})
                    self.assertFalse(result.isError,result)
                    self.assertIn('MCP reply',str(result))
            if not stdio: return
            parameters=StdioServerParameters(command=sys.executable,
                args=[str(Path(__file__).with_name('common_mcp.py'))],
                env={**os.environ,'COMMON_SERVER_URL':f'http://127.0.0.1:{port}','COMMON_AGENT_TOKEN':self.agent['token']})
            async with stdio_client(parameters) as (read,write):
                async with ClientSession(read,write) as client:
                    await client.initialize()
                    result=await client.call_tool('chat_read_messages',{'room_id':'room-global-control'})
                    self.assertFalse(result.isError,result)
                    self.assertIn('MCP reply',str(result))
        finally:
            server.should_exit=True;await task

    async def test_end_to_end_grok_lmstudio_mcp_handoff_and_revocation(self):
        """Full round-trip: Human @everyone -> Grok (web) -> LM Studio (local) -> MCP agent -> hop limit & revocation."""
        room_id='room-global-control'
        await self.db.execute_write('UPDATE rooms SET max_consecutive_agent_hops=4 WHERE id=?',(room_id,))
        grok_inv=await self.chat.invite(self.owner,room_id,'MEMBER','EXTERNAL_AGENT')
        grok=await self.chat.redeem(grok_inv['invite_token'],'Grok',description='Web Search AI',model='grok-web')
        await self.db.execute_write("UPDATE participants SET principal_type='PRIMARY_AI', provider_kind='GROK' WHERE id=?",(grok['participant_id'],))
        lms_inv=await self.chat.invite(self.owner,room_id,'MEMBER','EXTERNAL_AGENT')
        lms=await self.chat.redeem(lms_inv['invite_token'],'LM Studio',description='Local Qwen Coder',model='qwen2.5-coder')
        await self.db.execute_write("UPDATE participants SET provider_kind='LOCAL' WHERE id=?",(lms['participant_id'],))
        obs_inv=await self.chat.invite(self.owner,room_id,'OBSERVER','HUMAN')
        observer=await self.chat.redeem(obs_inv['invite_token'],'Observer Guest')
        rhum_inv=await self.chat.invite(self.owner,room_id,'MEMBER','HUMAN')
        remote_human=await self.chat.redeem(rhum_inv['invite_token'],'Remote Human')
        owner_hdr={'Authorization':'Bearer '+self.owner_token}

        sock=socket.socket();sock.bind(('127.0.0.1',0));sock.listen(32)
        port=sock.getsockname()[1]
        app_with_port=create_app(self.chat,self.owner,self.owner_token,bound_port=port)
        server=uvicorn.Server(uvicorn.Config(app_with_port,log_level='error',access_log=False))
        task=asyncio.create_task(server.serve(sockets=[sock]))
        try:
            for _ in range(100):
                if server.started: break
                await asyncio.sleep(.02)
            base=f'http://127.0.0.1:{port}'
            async with httpx.AsyncClient(base_url=base,timeout=15.0) as http:
                # 0. HTML/JS & invite fallback without COMMON_PUBLIC_URL & Observer role
                self.assertEqual((await http.get('/')).status_code,200)
                self.assertIn('send_message',(await http.get('/chat.js')).text)
                inv_local=await http.post('/api/create_invite',headers=owner_hdr,json={'room_id':room_id,'principal_type':'EXTERNAL_AGENT'})
                self.assertEqual(inv_local.status_code,200)
                self.assertTrue(inv_local.json().get('local_only'))
                obs_send=await http.post('/api/send_message',headers={'Authorization':'Bearer '+observer['token']},json={'room_id':room_id,'text':'blocked','nonce':'o1'})
                self.assertEqual(obs_send.status_code,403)

                # 1a. Desktop-saved message marks desktop_dispatched=1 so poll_desktop never double-executes it,
                # while still queuing durable delivery for external MCP agent.
                desk_id,_,_=await self.db.insert_message(room_id,self.owner,'HUMAN','desktop @everyone check','desk-n1')
                await self.chat.route_local_message(self.owner,room_id,desk_id,'desktop @everyone check',[grok['participant_id'],lms['participant_id'],self.agent['participant_id']])
                self.assertIsNone((await http.post('/api/desktop_poll',headers=owner_hdr,json={'protocol':2,'supported_ids':[grok['participant_id'],lms['participant_id']],'leases':[]})).json()['work'])
                # Complete desktop direct replies (lease=None) and clear MCP inbox item cleanly for main flow below
                desk_grok,_,_=await self.db.insert_message(room_id,grok['participant_id'],'PRIMARY_AI','Desktop ack.','dg-1')
                await self.db.execute_write('UPDATE messages SET parent_message_id=? WHERE id=?',(desk_id,desk_grok))
                await self.chat.route_local_reply(self.owner,desk_grok,None)
                self.assertEqual(len(await self.chat.inbox(grok['participant_id'])),0)

                # 1b. Remote human posts @everyone via HTTP -> durable inbox deliveries for all 3 eligible AIs (Grok, LM Studio, MCP)
                send_rh=await http.post('/api/send_message',headers={'Authorization':'Bearer '+remote_human['token']},json={'room_id':room_id,'text':'@everyone review auth and patch','recipients':['@everyone'],'nonce':'rh-n1'})
                self.assertEqual(send_rh.status_code,200,send_rh.text)
                root_id=send_rh.json()['message_id']
                mcp_inbox_initial=await self.chat.inbox(self.agent['participant_id'])
                self.assertEqual([d['message_id'] for d in mcp_inbox_initial],[desk_id,root_id])

                # 2. Desktop claims ONLY local/web providers (never self.agent MCP!)
                poll1=await http.post('/api/desktop_poll',headers=owner_hdr,json={'protocol':2,'supported_ids':[grok['participant_id'],self.agent['participant_id']],'leases':[]})
                self.assertEqual(poll1.status_code,200)
                work1=poll1.json()['work']
                self.assertEqual(work1['recipient_id'],grok['participant_id'])
                # Simulated Grok reply delegates specifically to LM Studio via HANDOFF convention
                lms_handle=lms['handle']
                grok_mid,_,_=await self.db.insert_message(room_id,grok['participant_id'],'PRIMARY_AI',f'Initial triage complete.\nHANDOFF: {lms_handle}','grok-n1')
                await self.db.execute_write('UPDATE messages SET parent_message_id=? WHERE id=?',(root_id,grok_mid))
                pub1=await http.post('/api/publish_local_reply',headers=owner_hdr,json={'message_id':grok_mid,'lease':work1['lease']})
                self.assertEqual(pub1.status_code,200,pub1.text)
                self.assertEqual(pub1.json()['recipient_ids'],[lms['participant_id']])

                # 3. Desktop claims LM Studio delivery (for root @everyone, then for Grok's handoff with parent_chain & roster)
                poll2a=await http.post('/api/desktop_poll',headers=owner_hdr,json={'protocol':2,'supported_ids':[lms['participant_id']],'leases':[]})
                work2a=poll2a.json()['work']
                self.assertEqual(work2a['message_id'],root_id)
                lms_ack,_,_=await self.db.insert_message(room_id,lms['participant_id'],'EXTERNAL_AGENT','Reviewing repo context now.','lms-n0')
                await self.db.execute_write('UPDATE messages SET parent_message_id=? WHERE id=?',(root_id,lms_ack))
                await http.post('/api/publish_local_reply',headers=owner_hdr,json={'message_id':lms_ack,'lease':work2a['lease']})

                poll2=await http.post('/api/desktop_poll',headers=owner_hdr,json={'protocol':2,'supported_ids':[lms['participant_id']],'leases':[]})
                self.assertEqual(poll2.status_code,200)
                work2=poll2.json()['work']
                self.assertEqual(work2['message_id'],grok_mid)
                self.assertEqual([m['id'] for m in work2['context']['parent_chain']],[root_id])
                mcp_handle=self.agent['handle']
                lms_mid,_,_=await self.db.insert_message(room_id,lms['participant_id'],'EXTERNAL_AGENT',f'Local benchmark ready; please patch tests {mcp_handle}','lms-n1')
                await self.db.execute_write('UPDATE messages SET parent_message_id=? WHERE id=?',(grok_mid,lms_mid))
                pub2=await http.post('/api/publish_local_reply',headers=owner_hdr,json={'message_id':lms_mid,'lease':work2['lease']})
                self.assertEqual(pub2.status_code,200,pub2.text)
                self.assertEqual(pub2.json()['recipient_ids'],[self.agent['participant_id']])

                # 4. External MCP agent inspects schemas, claims, renews, gets context, replies & completes over Streamable HTTP MCP
                async with streamablehttp_client(f'{base}/mcp/',headers={'Authorization':'Bearer '+self.agent['token']}) as (read,write,_):
                    async with ClientSession(read,write) as client:
                        await client.initialize()
                        tools=(await client.list_tools()).tools
                        by_name={t.name:t for t in tools}
                        self.assertGreaterEqual(len(by_name),10)
                        for expected in ('chat_list_rooms','chat_list_members','chat_read_messages','chat_get_context','chat_send_message','chat_get_inbox','chat_claim_delivery','chat_renew_delivery','chat_complete_delivery','chat_wait_for_events'):
                            self.assertIn(expected,by_name)
                            self.assertIsNotNone(by_name[expected].inputSchema)
                            self.assertIsNotNone(by_name[expected].outputSchema)
                        ctx_res=await client.call_tool('chat_get_context',{'room_id':room_id,'message_id':lms_mid})
                        self.assertFalse(ctx_res.isError,ctx_res)
                        ctx_data=ctx_res.structuredContent
                        self.assertEqual(ctx_data['triggering_message']['id'],lms_mid)
                        self.assertEqual([m['id'] for m in ctx_data['parent_chain']],[root_id,grok_mid])
                        claim_res=await client.call_tool('chat_claim_delivery',{'message_id':lms_mid})
                        self.assertFalse(claim_res.isError,claim_res)
                        lease=claim_res.structuredContent['lease']
                        renew_res=await client.call_tool('chat_renew_delivery',{'message_id':lms_mid,'lease':lease})
                        self.assertFalse(renew_res.isError,renew_res)
                        send_res=await client.call_tool('chat_send_message',{'room_id':room_id,'text':'Tests patched cleanly.','recipients':[grok['participant_id']],'nonce':'mcp-patch-1','parent_message_id':lms_mid})
                        self.assertFalse(send_res.isError,send_res)
                        reply_id=send_res.structuredContent['message_id']
                        # Retry with same nonce does not duplicate
                        retry_res=await client.call_tool('chat_send_message',{'room_id':room_id,'text':'Tests patched cleanly.','recipients':[grok['participant_id']],'nonce':'mcp-patch-1','parent_message_id':lms_mid})
                        self.assertTrue(retry_res.structuredContent['duplicate'])
                        self.assertEqual(retry_res.structuredContent['message_id'],reply_id)
                        comp_res=await client.call_tool('chat_complete_delivery',{'message_id':lms_mid,'lease':lease,'response_id':reply_id})
                        self.assertFalse(comp_res.isError,comp_res)

                # 5. Revoking the MCP agent blocks subsequent HTTP/MCP requests immediately
                rev=await http.post('/api/revoke_member',headers=owner_hdr,json={'room_id':room_id,'participant_id':self.agent['participant_id']})
                self.assertEqual(rev.status_code,200,rev.text)
                self.assertTrue(rev.json()['revoked'])
                after_rev=await http.post('/api/list_rooms',headers={'Authorization':'Bearer '+self.agent['token']},json={})
                self.assertEqual(after_rev.status_code,403)
        finally:
            server.should_exit=True;await task

if __name__=='__main__':unittest.main()
