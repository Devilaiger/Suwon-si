import asyncio
import json
import os
import secrets
import shutil
import socket
import subprocess
import tempfile
import time
import unittest
import uuid
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import AsyncMock, patch

import httpx
import uvicorn

from agent_bridge.__main__ import ADAPTERS, Gateway, HTTP_LIMITS, run_bridge, server_origin
from agent_bridge.adapters.acp import ACP
from agent_bridge.adapters.antigravity_cli import AntigravityCLI, DENY
from agent_bridge.adapters.base import AdapterError, Runtime, provider_env, stop
from agent_bridge.adapters.codex_cli import CodexCLI
from collaboration import Collaboration
from collaboration_http import create_app
from db import DatabaseManager


class BridgeBoundaryTests(unittest.IsolatedAsyncioTestCase):
    async def test_attached_mode_does_not_launch_a_managed_process(self):
        for provider in (CodexCLI, AntigravityCLI):
            status = await provider(Path('missing-provider')).probe('attached', Path.cwd())
            self.assertEqual(status.status, 'unsupported')
            self.assertEqual(status.capabilities['attach'], 'unsupported')

    def test_remote_bridge_requires_https(self):
        self.assertEqual(server_origin('https://common.example/'), 'https://common.example')
        self.assertEqual(server_origin('http://127.0.0.1:8765'), 'http://127.0.0.1:8765')
        for unsafe in ('http://common.example', 'https://token@common.example', 'https://common.example/path'):
            with self.assertRaises(ValueError):
                server_origin(unsafe)

    async def test_codex_lost_stream_after_start_is_ambiguous(self):
        session = 'b4e9775f-1e75-413c-9f57-544533b94bdb'
        adapter = CodexCLI(Path('unused'))
        for terminal_event, code, ambiguous in (
            (None, 'interrupted', True),
            ({'type': 'item.updated', 'item': None}, 'protocol_error', True),
            ({'type': 'turn.failed'}, 'turn_failed', False),
        ):
            with self.subTest(terminal_event=terminal_event):
                stdout = asyncio.StreamReader()
                events = [{'type': 'thread.started', 'thread_id': session}, {'type': 'turn.started'}]
                if terminal_event is not None:
                    events.append(terminal_event)
                stdout.feed_data(''.join(json.dumps(event) + '\n' for event in events).encode())
                stdout.feed_eof()
                progress = AsyncMock()
                with self.assertRaises(AdapterError) as failure:
                    await adapter._stream(SimpleNamespace(stdout=stdout), session, progress)
                self.assertEqual((failure.exception.code, failure.exception.ambiguous), (code, ambiguous))
                progress.assert_awaited_once_with('running', session, None)

    async def test_acp_broken_pipe_is_ambiguous_only_for_prompt(self):
        for method, ambiguous in (('session/load', False), ('session/prompt', True)):
            with self.subTest(method=method):
                acp = ACP(SimpleNamespace())
                acp.send = AsyncMock(side_effect=BrokenPipeError)
                with self.assertRaises(AdapterError) as failure:
                    await acp.request(method, {})
                self.assertEqual((failure.exception.code, failure.exception.ambiguous), ('interrupted', ambiguous))

    async def test_acp_malformed_prompt_update_is_an_adapter_error(self):
        stdout = asyncio.StreamReader()
        stdout.feed_data(b'{"jsonrpc":"2.0","method":"session/update","params":null}\n')
        stdout.feed_eof()
        acp = ACP(SimpleNamespace(stdout=stdout))
        acp.send = AsyncMock()
        on_update = AsyncMock()
        with self.assertRaises(AdapterError) as failure:
            await acp.request('session/prompt', {}, on_update)
        self.assertEqual((failure.exception.code, failure.exception.ambiguous), ('protocol_error', True))
        on_update.assert_not_called()


class DesktopQueueFixture:
    """Proof for an already-open disposable chat. Room content never reaches Codex."""

    def __init__(self, executable, conversation_id):
        self.executable = executable
        self.conversation_id = conversation_id
        self.observer = None
        self.request_id = 0
        self.replies = iter(('COMMON_BRIDGE_ONE', 'COMMON_BRIDGE_TWO'))

    async def send(self, **message):
        self.observer.stdin.write((json.dumps(message) + '\n').encode())
        await self.observer.stdin.drain()

    async def read(self, method, params):
        self.request_id += 1
        await self.send(id=self.request_id, method=method, params=params)
        while line := await asyncio.wait_for(self.observer.stdout.readline(), 8):
            event = json.loads(line)
            if event.get('id') == self.request_id:
                if 'result' in event:
                    return event['result']
                break
        raise AdapterError('protocol_error')

    async def thread(self, workspace, include_turns):
        result = await self.read('thread/read', {
            'threadId': self.conversation_id, 'includeTurns': include_turns,
        })
        thread = result['thread']
        if thread['id'] != self.conversation_id or Path(thread['cwd']).resolve() != workspace:
            raise AdapterError('attach_failed')
        return thread

    async def probe(self, mode, workspace):
        if mode != 'attached':
            return Runtime('unsupported')
        self.observer = await asyncio.create_subprocess_exec(
            self.executable, 'app-server', '--stdio', cwd=workspace, env=provider_env(),
            stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.DEVNULL, limit=1024 * 1024)
        await self.read('initialize', {'clientInfo': {'name': 'common-desktop-proof', 'version': '1.0.0'}})
        await self.send(method='initialized')
        await self.thread(workspace, False)
        return Runtime('listening')

    async def turn(self, workspace, mode, conversation_id, _room_prompt, progress):
        if mode != 'attached' or conversation_id != self.conversation_id:
            raise AdapterError('attach_failed')
        await self.thread(workspace, False)
        expected = next(self.replies)
        marker = uuid.uuid4().hex
        prompt = f'Synthetic Common attachment test {marker}. Reply exactly {expected}. Use no tools.'
        queued = await asyncio.create_subprocess_exec(
            self.executable, 'queue', '--thread', conversation_id, '--message', prompt,
            cwd=workspace, env=provider_env(), stdout=asyncio.subprocess.DEVNULL,
            stderr=asyncio.subprocess.DEVNULL)
        try:
            if await asyncio.wait_for(queued.wait(), 10):
                raise AdapterError('interrupted', ambiguous=True)
        finally:
            await stop(queued)
        deadline = time.monotonic() + 35
        while time.monotonic() < deadline:
            thread = await self.thread(workspace, True)
            for turn in reversed(thread['turns']):
                items = turn['items']
                if not any(item['type'] == 'userMessage' and any(
                    entry.get('text') == prompt for entry in item['content']) for item in items):
                    continue
                if turn['status'] == 'completed':
                    text_replies = [item['text'] for item in items if item['type'] == 'agentMessage']
                    if not text_replies or text_replies[-1].strip() != expected:
                        raise AdapterError('protocol_error')
                    await progress('running', conversation_id, None)
                    print(f'desktop receipt session={conversation_id} turn={turn["id"]} status=completed', flush=True)
                    return text_replies[-1]
                # A different App Server can see the partial rollout before Desktop finishes it.
                # This fixture waits for a persisted completion and never queues the marker again.
            await asyncio.sleep(1)
        raise AdapterError('interrupted', ambiguous=True)

    async def close(self):
        if self.observer is not None:
            await stop(self.observer)
            self.observer = None


class LiveAgentBridgeTests(unittest.IsolatedAsyncioTestCase):
    @unittest.skipUnless(os.environ.get('COMMON_TEST_CODEX_DESKTOP_THREAD'),
                         'requires a previously opened, disposable Codex desktop thread and live inference')
    async def test_codex_desktop_common_mentions_on_existing_thread(self):
        executable = Path(os.environ['COMMON_TEST_CODEX']).resolve(strict=True)
        workspace = Path(os.environ['COMMON_TEST_CODEX_DESKTOP_WORKSPACE']).resolve(strict=True)
        self.assertEqual(workspace.parent, Path(tempfile.gettempdir()).resolve())
        self.assertTrue(workspace.name.startswith('common-attachment-proof-'))
        conversation = str(uuid.UUID(os.environ['COMMON_TEST_CODEX_DESKTOP_THREAD']))
        fixture = DesktopQueueFixture(executable, conversation)
        with tempfile.TemporaryDirectory(prefix='common-live-desktop-') as directory:
            with patch.dict(ADAPTERS, {'codex': lambda _executable: fixture}):
                await self._run_fixture(Path(directory), workspace, executable, 'codex', conversation)

    @unittest.skipUnless(os.environ.get('COMMON_TEST_CODEX'), 'requires a signed-in Codex CLI and live inference')
    async def test_codex_human_and_agent_handoff_in_same_session(self):
        executable = Path(os.environ['COMMON_TEST_CODEX']).resolve(strict=True)
        with tempfile.TemporaryDirectory(prefix='common-live-bridge-') as directory:
            root = Path(directory)
            workspace = root / 'workspace'
            workspace.mkdir()
            subprocess.run([shutil.which('git'), 'init', '--quiet', str(workspace)], check=True,
                           env=provider_env())
            await self._run_fixture(root, workspace, executable, 'codex')

    @unittest.skipUnless(os.environ.get('COMMON_TEST_AGY'), 'requires Antigravity CLI ACP and live inference')
    async def test_antigravity_cli_human_and_agent_handoff_in_same_session(self):
        executable = Path(os.environ['COMMON_TEST_AGY']).resolve(strict=True)
        with tempfile.TemporaryDirectory(prefix='common-live-acp-') as directory:
            root = Path(directory)
            workspace = root / 'workspace'
            workspace.mkdir()
            profile = root / 'profile'
            settings = profile / 'antigravity-cli' / 'settings.json'
            settings.parent.mkdir(parents=True)
            settings.write_text(json.dumps({
                'permissions': {'deny': sorted(DENY)}, 'toolPermission': 'strict',
                'allowNonWorkspaceAccess': False,
            }), encoding='utf-8')
            with patch.dict(os.environ, {'COMMON_AGY_PROFILE': str(profile)}):
                await self._run_fixture(root, workspace, executable, 'antigravity_cli')

    @unittest.skipUnless(os.environ.get('COMMON_TEST_CLAUDE_FCC'), 'requires FCC and live inference')
    async def test_claude_fcc_human_and_agent_handoff_in_same_session(self):
        executable = Path(os.environ['COMMON_TEST_CLAUDE_FCC']).resolve(strict=True)
        with tempfile.TemporaryDirectory(prefix='common-live-fcc-') as directory:
            root = Path(directory)
            workspace = root / 'workspace'
            workspace.mkdir()
            await self._run_fixture(root, workspace, executable, 'claude_fcc')

    async def _run_fixture(self, root, workspace, executable, provider, attached_conversation=None):
        room = 'room-global-control'
        db = DatabaseManager(str(root / 'chat.db'))
        await db.start()
        chat = Collaboration(db)
        await chat.start()
        owner = (await db.fetch_one("SELECT id FROM participants WHERE handle='@user'"))['id']
        token = secrets.token_urlsafe(32)
        participants = []
        for name in ('Fixture ' + provider, 'Fixture handoff source'):
            invitation = await chat.invite(owner, room, principal_type='EXTERNAL_AGENT')
            participants.append(await chat.redeem(invitation['invite_token'], name))
        agent, sender = (entry['participant_id'] for entry in participants)

        sock = socket.socket()
        sock.bind(('127.0.0.1', 0))
        sock.listen(16)
        port = sock.getsockname()[1]
        app = create_app(chat, owner, token, bound_port=port)
        server = uvicorn.Server(uvicorn.Config(app, log_level='warning', access_log=False))
        server_task = asyncio.create_task(server.serve(sockets=[sock]))
        try:
            for _ in range(100):
                if server.started:
                    break
                await asyncio.sleep(0.02)
            self.assertTrue(server.started)
            base = f'http://127.0.0.1:{port}'
            async with httpx.AsyncClient(base_url=base, timeout=28, trust_env=False) as operator:
                enroll = await operator.post('/api/create_bridge_connection',
                    headers={'Authorization': 'Bearer ' + token}, json={
                        'room_id': room, 'participant_id': agent, 'provider': provider,
                        'mode': 'attached' if attached_conversation else 'managed',
                        'workspace': str(workspace), 'conversation_id': attached_conversation})
                self.assertEqual(enroll.status_code, 200, enroll.text)
                bridge_token = enroll.json()['bridge_token']
                async with httpx.AsyncClient(base_url=base, timeout=28, trust_env=False, limits=HTTP_LIMITS,
                    headers={'Authorization': 'Bearer ' + bridge_token}) as connection:
                    bridge = asyncio.create_task(run_bridge(Gateway(connection), executable, workspace))
                    try:
                        await self._check_turns(db, chat, room, owner, agent, sender, bridge, provider,
                                                attached_conversation)
                    finally:
                        bridge.cancel()
                        await asyncio.gather(bridge, return_exceptions=True)
        finally:
            server.should_exit = True
            await server_task
            await db.close()

    async def _check_turns(self, db, chat, room, owner, agent, sender, bridge, provider, attached_conversation):
        async def until(sql, values):
            for _ in range(180):
                if bridge.done():
                    self.fail(f'Bridge exited: {bridge.exception()!r}')
                row = await db.fetch_one(sql, values)
                if row:
                    return row
                await asyncio.sleep(0.5)
            self.fail('Timed out waiting for a bridge transition')

        await until("SELECT 1 FROM collaboration_bridge_sessions WHERE participant_id=? AND runtime_status='listening'", (agent,))
        self.assertIsNone(await db.fetch_one('SELECT 1 FROM agent_executions'))
        print(f'live {provider} bridge listening; idle executions=0', flush=True)
        sent = time.monotonic()
        first = await chat.send(owner, room, 'Reply with exactly COMMON_BRIDGE_ONE.', [agent], 'test-live-1')
        first_id = first['message_id']
        for index, (mid, expected) in enumerate(((first_id, 'COMMON_BRIDGE_ONE'), (None, 'COMMON_BRIDGE_TWO'))):
            if mid is None:
                sent = time.monotonic()
                handoff = await chat.send(sender, room, 'Reply with exactly COMMON_BRIDGE_TWO.', [agent],
                                          'test-live-2', first_id)
                mid = handoff['message_id']
            outcome = await until("""SELECT e.id,e.state,e.actual_mode,e.error_code,m.content_text,m.parent_message_id,m.sender_id,
                c.conversation_id,(SELECT COUNT(*) FROM messages WHERE parent_message_id=e.message_id
                AND sender_id=e.participant_id) AS responses FROM agent_executions e
                LEFT JOIN agent_conversations c ON c.participant_id=e.participant_id
                LEFT JOIN collaboration_deliveries d ON d.message_id=e.message_id AND d.recipient_id=e.participant_id
                LEFT JOIN messages m ON m.id=d.response_id WHERE e.message_id=?
                AND e.state IN ('completed','failed','ambiguous','cancelled')""", (mid,))
            self.assertEqual(outcome['state'], 'completed', outcome['error_code'])
            self.assertEqual(outcome['content_text'].strip(), expected)
            self.assertEqual(outcome['parent_message_id'], mid)
            self.assertEqual(outcome['sender_id'], agent)
            self.assertEqual(outcome['responses'], 1)
            self.assertEqual(outcome['actual_mode'], 'attached' if attached_conversation else 'managed')
            if attached_conversation:
                self.assertEqual(outcome['conversation_id'], attached_conversation)
            if index == 0:
                conversation = outcome['conversation_id']
                self.assertTrue(conversation)
            else:
                self.assertEqual(outcome['conversation_id'], conversation)
            latency_ms = round((time.monotonic() - sent) * 1000)
            print(f'live {provider} {("human", "agent")[index]} execution={outcome["id"]} '
                  f'session={conversation} responses={outcome["responses"]} latency_ms={latency_ms}', flush=True)
