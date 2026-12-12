import asyncio
import os
import secrets
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import httpx

from collaboration import Collaboration
from collaboration_http import create_app
from db import DatabaseManager
from agent_bridge.__main__ import Gateway, run_delivery
from local_agent_launch import LocalAgentLaunch


class AgentGatewayTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.db = DatabaseManager(str(Path(self.temp.name) / 'chat.db'))
        await self.db.start()
        self.addAsyncCleanup(self.db.close)
        self.chat = Collaboration(self.db)
        await self.chat.start()
        self.room = 'room-global-control'
        self.owner = (await self.db.fetch_one("SELECT id FROM participants WHERE handle='@user'"))['id']
        self.owner_token = secrets.token_urlsafe(32)
        invitation = await self.chat.invite(self.owner, self.room, principal_type='EXTERNAL_AGENT')
        self.agent = await self.chat.redeem(invitation['invite_token'], 'Codex')
        self.pid = self.agent['participant_id']
        self.app = create_app(self.chat, self.owner, self.owner_token, bound_port=8765)
        transport = httpx.ASGITransport(app=self.app)
        self.http = httpx.AsyncClient(transport=transport, base_url='http://127.0.0.1')
        self.addAsyncCleanup(self.http.aclose)
        response = await self.post('create_bridge_connection', self.owner_token, {
            'room_id': self.room, 'participant_id': self.pid, 'provider': 'codex',
            'mode': 'managed', 'workspace': self.temp.name})
        self.assertEqual(response.status_code, 200, response.text)
        self.token = response.json()['bridge_token']

    async def post(self, operation, token, body):
        return await self.http.post('/api/' + operation, headers={'Authorization': 'Bearer ' + token}, json=body)

    async def worker(self, operation, **body):
        return await self.post('bridge_worker/' + operation, self.token, body)

    async def send(self, nonce='trigger'):
        return (await self.chat.send(self.owner, self.room, 'Fixture request', [self.pid], nonce))['message_id']

    async def claim(self, mid):
        response = await self.worker('claim', message_id=mid)
        self.assertEqual(response.status_code, 200, response.text)
        return {key: response.json()[key] for key in ('execution_id', 'lease')}

    @unittest.skipUnless(os.name == 'nt', 'Copilot CLI sign-in is available on Windows')
    async def test_copilot_sign_in_requires_the_local_operator(self):
        with patch.object(LocalAgentLaunch, 'sign_in_copilot', return_value={'sign_in_started': True}) as sign_in:
            for token in (self.agent['token'], self.token):
                self.assertEqual((await self.post('sign_in_copilot', token, {})).status_code, 403)
            sign_in.assert_not_called()
            response = await self.post('sign_in_copilot', self.owner_token, {})
            self.assertEqual(response.json(), {'sign_in_started': True})
            sign_in.assert_awaited_once()

    async def test_local_restart_only_reauthenticates_explicit_local_launches(self):
        with self.assertRaises(PermissionError):
            await self.chat.gateway.reconnect_local(self.room, self.pid)
        fixture = await self.chat.gateway.enroll(self.owner, self.room, self.pid, 'codex', 'managed',
                                                self.temp.name, local=True)
        rotated = await self.chat.gateway.reconnect_local(self.room, self.pid)
        self.assertNotEqual(rotated['bridge_token'], fixture['bridge_token'])
        self.assertEqual(rotated['participant_id'], self.pid)
        with self.assertRaises(PermissionError):
            await self.chat.gateway._auth(fixture['bridge_token'])
        second = await self.chat.redeem((await self.chat.invite(
            self.owner, self.room, principal_type='EXTERNAL_AGENT'))['invite_token'], 'Second Codex')
        with self.assertRaisesRegex(ValueError, 'already has an automatic teammate'):
            await self.chat.gateway.enroll(self.owner, self.room, second['participant_id'], 'codex',
                                         'managed', self.temp.name, local=True)
        await self.chat.revoke_agent(self.owner, self.room, self.pid)
        with self.assertRaises(PermissionError):
            await self.chat.gateway.reconnect_local(self.room, self.pid)

    async def test_adopting_a_passive_teammate_preserves_its_pending_tags_and_owns_replies(self):
        async def enroll_passive(name):
            invite = await self.chat.invite(self.owner, self.room, principal_type='EXTERNAL_AGENT')
            return await self.chat.redeem(invite['invite_token'], name)

        chosen = await enroll_passive('Existing Codex')
        manual = await enroll_passive('Other MCP')
        pid = chosen['participant_id']
        other = manual['participant_id']
        mid = (await self.chat.send(self.owner, self.room, 'Fixture tags', [pid, other],
                                    'existing-teammates'))['message_id']
        lease = await self.chat.claim(other, mid)
        with self.assertRaisesRegex(ValueError, 'already claimed'):
            await self.chat.gateway.enroll(self.owner, self.room, other, 'codex', 'managed', self.temp.name,
                                         local=True, use_existing_teammate=True, include_pending=True)
        self.assertEqual((await self.chat.renew(other, mid, lease['lease']))['lease_seconds'], 120)

        binding = await self.chat.gateway.enroll(self.owner, self.room, pid, 'codex', 'managed', self.temp.name,
                                                local=True, use_existing_teammate=True, include_pending=True)
        self.assertEqual(await self.chat.authenticate(chosen['token']), pid)
        self.assertEqual(await self.chat.inbox(pid), [])
        with self.assertRaisesRegex(ValueError, 'automatic worker'):
            await self.chat.claim(pid, mid)
        with self.assertRaisesRegex(ValueError, 'automatic worker'):
            await self.chat.send(pid, self.room, 'Manual duplicate', [], 'manual-duplicate', mid)
        token = binding['bridge_token']
        self.assertEqual(await self.chat.gateway.wait(token, 'listening', 0), {'message_id': mid})
        claim = await self.chat.gateway.claim(token, mid)
        for state in ('activating', 'running', 'generating'):
            await self.chat.gateway.progress(token, claim['execution_id'], claim['lease'], state)
        reply = await self.chat.gateway.complete(token, claim['execution_id'], claim['lease'], 'Managed answer', [])
        self.assertEqual(await self.db.fetch_one('SELECT sender_id,parent_message_id FROM messages WHERE id=?',
                                               (reply['message_id'],)), {'sender_id': pid, 'parent_message_id': mid})

    async def test_local_automatic_worker_starts_after_existing_messages_unless_owner_releases_them(self):
        invitation = await self.chat.invite(self.owner, self.room, principal_type='EXTERNAL_AGENT')
        agent = await self.chat.redeem(invitation['invite_token'], 'Existing Antigravity')
        pid = agent['participant_id']
        older = (await self.chat.send(self.owner, self.room, 'An older tag', [pid], 'older-tag'))['message_id']
        binding = await self.chat.gateway.enroll(self.owner, self.room, pid, 'antigravity_cli', 'managed',
                                                self.temp.name, local=True, use_existing_teammate=True)
        token = binding['bridge_token']
        self.assertEqual(await self.chat.gateway.wait(token, 'listening', 0), {})
        with self.assertRaisesRegex(ValueError, 'Delivery unavailable'):
            await self.chat.gateway.claim(token, older)
        self.assertEqual([delivery['message_id'] for delivery in await self.chat.inbox(pid)], [older])
        fresh = (await self.chat.send(self.owner, self.room, 'A fresh tag', [pid], 'fresh-tag'))['message_id']
        rotated = await self.chat.gateway.reconnect_local(self.room, pid)
        token = rotated['bridge_token']
        self.assertEqual(await self.chat.gateway.wait(token, 'listening', 0), {'message_id': fresh})
        status = await self.chat.gateway.status(self.owner, self.room)
        runtime = next(row for row in status['runtimes'] if row['participant_id'] == pid)
        self.assertEqual((runtime['queued'], runtime['older_queued']), (1, 1))
        await self.chat.gateway.include_local_backlog(self.owner, self.room, pid)
        self.assertEqual(await self.chat.gateway.wait(token, 'listening', 0), {'message_id': older})
        self.assertEqual(await self.chat.inbox(pid), [])

    async def test_wait_claim_renew_and_publish_once(self):
        waiter = asyncio.create_task(self.worker('wait', status='listening', timeout_seconds=3))
        await asyncio.sleep(0.05)
        self.assertFalse(waiter.done())
        mid = await self.send()
        self.assertEqual((await asyncio.wait_for(waiter, 1)).json(), {'message_id': mid})
        one, two = await asyncio.gather(self.worker('claim', message_id=mid), self.worker('claim', message_id=mid))
        self.assertEqual(sorted((one.status_code, two.status_code)), [200, 400])
        claim = (one if one.is_success else two).json()
        ownership = {key: claim[key] for key in ('execution_id', 'lease')}
        self.assertEqual((await self.worker('complete', **ownership, text='Too early')).status_code, 400)
        self.assertEqual((await self.worker('context', **ownership)).json()['triggering_message']['id'], mid)
        self.assertEqual((await self.worker('progress', **ownership, state='activating')).status_code, 200)
        self.assertEqual((await self.worker('progress', **ownership, state='running', conversation_id='test-session')).status_code, 200)
        self.assertEqual((await self.worker('renew', **ownership)).json()['lease_seconds'], 120)
        self.assertEqual((await self.worker('progress', **ownership, state='generating',
                                            preview='Synthetic preview')).status_code, 200)
        status = await self.post('bridge_status', self.owner_token, {'room_id': self.room})
        self.assertEqual(status.json()['executions'][0]['preview'], 'Synthetic preview')
        self.assertEqual(status.json()['executions'][0]['actual_mode'], 'managed')
        one = await self.worker('complete', **ownership, text='Synthetic result')
        two = await self.worker('complete', **ownership, text='Synthetic result')
        self.assertEqual(one.status_code, 200, one.text)
        self.assertEqual(two.json()['message_id'], one.json()['message_id'])
        self.assertTrue(two.json()['duplicate'])
        row = await self.db.fetch_one("""SELECT d.state,d.response_id,m.parent_message_id,m.sender_id
          FROM collaboration_deliveries d JOIN messages m ON m.id=d.response_id WHERE d.message_id=?""", (mid,))
        self.assertEqual(row, {'state': 'completed', 'response_id': one.json()['message_id'],
                               'parent_message_id': mid, 'sender_id': self.pid})
        self.assertEqual((await self.worker('identify')).json()['conversation_id'], 'test-session')

    @unittest.skipUnless(os.name == 'nt', 'automatic direct-message launch is available on Windows')
    async def test_desktop_dm_routes_to_a_separate_managed_binding(self):
        root = Path(self.temp.name)
        source = await self.chat.gateway.enroll(self.owner, self.room, self.pid, 'codex', 'managed',
                                                str(root / 'source'), local=True)
        dm = 'dm-codex-fixture'
        await self.db.execute_write("""INSERT INTO rooms(id,title,room_kind,created_at_ms,updated_at_ms)
            VALUES(?,'DM: Codex','DIRECT',0,0)""", (dm,))
        for participant, role in ((self.owner, 'OWNER'), (self.pid, 'MEMBER')):
            await self.db.execute_write("""INSERT INTO room_participants
                (room_id,participant_id,room_role,can_invoke_tools,joined_at_ms) VALUES(?,?,?,1,0)""",
                (dm, participant, role))
        older, *_ = await self.db.insert_message(dm, self.owner, 'HUMAN', 'Old DM', 'dm-old')
        self.chat.on_direct_message = None
        await self.chat.route_local_message(self.owner, dm, older, 'Old DM', [self.pid])
        launcher = LocalAgentLaunch(self.chat, 8765)
        self.chat.on_direct_message = launcher.on_direct_message
        mid, *_ = await self.db.insert_message(dm, self.owner, 'HUMAN', 'Fresh DM', 'dm-fresh')
        runtime = (root / 'codex.exe', root / 'direct', object())
        with (patch.object(launcher, 'runtime', return_value=runtime),
              patch.object(launcher, 'start') as start):
            await self.chat.route_local_message(self.owner, dm, mid, 'Fresh DM', [self.pid])
            await self.chat.route_local_message(self.owner, dm, mid, 'Fresh DM', [self.pid])
        start.assert_called_once()
        binding = start.call_args.args[0]
        self.assertEqual((binding['room_id'], binding['participant_id'], binding['workspace']),
                         (dm, self.pid, str(root / 'direct')))
        self.assertIsNone(binding['conversation_id'])
        self.assertEqual(await self.chat.gateway.wait(source['bridge_token'], 'listening', 0), {})
        token = binding['bridge_token']
        self.assertEqual(await self.chat.gateway.wait(token, 'listening', 0), {'message_id': mid})
        self.assertEqual([row['message_id'] for row in await self.chat.inbox(self.pid)], [older])
        claim = await self.chat.gateway.claim(token, mid)
        context = await self.chat.gateway.context(token, claim['execution_id'], claim['lease'])
        self.assertEqual(context['triggering_message']['room_id'], dm)
        self.assertEqual((await self.db.fetch_one('SELECT can_invoke_tools FROM room_participants WHERE room_id=? AND participant_id=?',
                                                 (dm, self.pid)))['can_invoke_tools'], 0)

    async def test_expiry_before_activation_requeues_and_after_activation_is_ambiguous(self):
        mid = await self.send()
        first = await self.claim(mid)
        await self.db.execute_write('UPDATE collaboration_deliveries SET lease_until_ms=0 WHERE message_id=?', (mid,))
        replacement = await self.claim(mid)
        self.assertNotEqual(first['execution_id'], replacement['execution_id'])
        self.assertEqual((await self.worker('progress', **replacement, state='activating')).status_code, 200)
        await self.db.execute_write('UPDATE collaboration_deliveries SET lease_until_ms=0 WHERE message_id=?', (mid,))
        self.assertEqual((await self.worker('wait', status='listening', timeout_seconds=0)).json(), {})
        self.assertEqual((await self.worker('claim', message_id=mid)).status_code, 400)
        self.assertEqual(await self.chat.inbox(self.pid), [])
        with self.assertRaises(ValueError):
            await self.chat.claim(self.pid, mid)
        status = await self.post('bridge_status', self.owner_token, {'room_id': self.room})
        self.assertEqual(status.json()['executions'][0]['state'], 'ambiguous')
        resolved = await self.post('resolve_bridge_execution', self.owner_token, {
            'room_id': self.room, 'execution_id': replacement['execution_id'], 'retry': True})
        self.assertEqual(resolved.status_code, 200, resolved.text)
        self.assertEqual((await self.worker('wait', status='listening', timeout_seconds=0)).json(), {'message_id': mid})

    async def test_credentials_isolation_and_revocation(self):
        self.assertEqual((await self.post('bridge_worker/identify', self.agent['token'], {})).status_code, 403)
        self.assertEqual((await self.post('bridge_worker/identify', self.owner_token, {})).status_code, 403)
        self.assertEqual((await self.post('get_inbox', self.token, {})).status_code, 403)
        mid = await self.send()
        self.assertEqual((await self.post('bridge_diagnostics', self.agent['token'],
                                         {'room_id': self.room})).status_code, 403)
        diagnostics = await self.post('bridge_diagnostics', self.owner_token, {'room_id': self.room})
        self.assertEqual(diagnostics.json()[0]['desktop_dispatch'], 'external_provider_excluded')
        desktop = await self.post('desktop_poll', self.owner_token, {
            'protocol': 2, 'supported_ids': [self.pid], 'leases': []})
        self.assertIsNone(desktop.json()['work'])
        ownership = await self.claim(mid)
        await self.chat.remove_member(self.owner, self.room, self.pid, revoke_credentials=True)
        self.assertEqual((await self.worker('renew', **ownership)).status_code, 403)
        self.assertEqual((await self.worker('claim', message_id=mid)).status_code, 403)

    async def test_stop_all_records_cancelling_until_worker_confirms(self):
        mid = await self.send()
        ownership = await self.claim(mid)
        await self.worker('progress', **ownership, state='activating')
        await self.worker('progress', **ownership, state='running')
        await self.chat.gateway.stop_room(self.room)
        self.assertTrue((await self.worker('renew', **ownership)).json()['cancelling'])
        self.assertEqual((await self.worker('complete', **ownership, text='Late')).status_code, 400)
        self.assertEqual((await self.worker('fail', **ownership, code='cancelled')).json()['state'], 'cancelled')
        self.assertEqual((await self.chat.messages(self.owner, self.room))[0]['id'], mid)

    async def test_bridge_worker_stops_provider_on_cancel_without_claiming_acknowledgment(self):
        mid = await self.send()
        claim = (await self.worker('claim', message_id=mid)).json()
        running, stopped = asyncio.Event(), asyncio.Event()

        class BlockingProvider:
            async def turn(self, workspace, mode, conversation_id, prompt, progress):
                await progress('running', 'synthetic-session', None)
                running.set()
                try:
                    await asyncio.Future()
                finally:
                    stopped.set()

        async with httpx.AsyncClient(transport=httpx.ASGITransport(app=self.app), base_url='http://127.0.0.1',
                                     headers={'Authorization': 'Bearer ' + self.token}) as http:
            with patch('agent_bridge.__main__.RENEW_INTERVAL', 0.03):
                worker = asyncio.create_task(run_delivery(Gateway(http), BlockingProvider(), claim, Path(self.temp.name)))
                try:
                    await asyncio.wait_for(running.wait(), 2)
                    response = await self.post('cancel_bridge_execution', self.owner_token, {
                        'room_id': self.room, 'execution_id': claim['execution_id']})
                    self.assertEqual(response.status_code, 200, response.text)
                    await asyncio.wait_for(worker, 2)
                finally:
                    worker.cancel()
                    await asyncio.gather(worker, return_exceptions=True)
        self.assertTrue(stopped.is_set())
        status = await self.post('bridge_status', self.owner_token, {'room_id': self.room})
        self.assertEqual(status.json()['executions'][0]['state'], 'ambiguous')
        self.assertEqual(status.json()['executions'][0]['error_code'], 'interrupted')
