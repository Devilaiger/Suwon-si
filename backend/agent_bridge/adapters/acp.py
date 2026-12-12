"""ACP v1 stdio transport for one serialized bridge session."""
import asyncio
import json
import time

from .base import AdapterError, provider_env, stop


MAX_RESPONSE_BYTES = 16384


class ACPError(AdapterError):
    def __init__(self, rpc_code):
        self.rpc_code = rpc_code
        super().__init__('turn_failed')


class ACP:
    def __init__(self, process):
        self.process = process
        self.next_id = 0

    @classmethod
    async def open(cls, executable, args, workspace, *, env=None):
        process = await asyncio.create_subprocess_exec(
            executable, *args, cwd=workspace, env=provider_env() if env is None else env, limit=512 * 1024,
            stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL)
        return cls(process)

    async def send(self, **message):
        self.process.stdin.write((json.dumps({'jsonrpc': '2.0', **message}) + '\n').encode())
        await self.process.stdin.drain()

    async def request(self, method, params, on_update=None, on_permission=None):
        ambiguous = method == 'session/prompt'
        try:
            return await self._exchange(method, params, on_update, on_permission, ambiguous)
        except OSError:
            raise AdapterError('interrupted', ambiguous=ambiguous) from None

    async def _exchange(self, method, params, on_update, on_permission, ambiguous):
        self.next_id += 1
        request_id = self.next_id
        await self.send(id=request_id, method=method, params=params)
        while True:
            try:
                line = await self.process.stdout.readline()
                if not line:
                    raise AdapterError('interrupted', ambiguous=ambiguous)
                message = json.loads(line)
                if not isinstance(message, dict) or message.get('jsonrpc') != '2.0':
                    raise ValueError()
            except (UnicodeError, ValueError):
                raise AdapterError('protocol_error', ambiguous=ambiguous) from None
            server_method = message.get('method')
            if server_method == 'session/update' and 'id' not in message:
                if on_update is not None:
                    params = message.get('params')
                    if not isinstance(params, dict) or not isinstance(params.get('update'), dict):
                        raise AdapterError('protocol_error', ambiguous=ambiguous)
                    await on_update(params)
            elif server_method and 'id' in message:
                if server_method == 'session/request_permission':
                    await self.send(id=message['id'], result={'outcome': {'outcome': 'cancelled'}})
                    if on_permission is not None:
                        await on_permission()
                else:
                    await self.send(id=message['id'], error={'code': -32601, 'message': 'Capability disabled'})
            elif message.get('id') == request_id:
                if 'error' in message:
                    error = message['error']
                    if not isinstance(error, dict) or type(error.get('code')) is not int:
                        raise AdapterError('protocol_error', ambiguous=ambiguous)
                    raise ACPError(error['code'])
                if isinstance(message.get('result'), dict):
                    return message['result']
                raise AdapterError('protocol_error', ambiguous=ambiguous)

    async def close(self):
        try:
            self.process.stdin.close()
        finally:
            await stop(self.process)


class ManagedACP:
    def __init__(self, executable):
        self.executable = executable
        self.acp = None
        self.capabilities = {}
        self.session_id = None

    async def _initialize(self, workspace, args, *, env=None):
        await self.close()
        self.acp = await ACP.open(self.executable, args, workspace, env=env)
        init = await asyncio.wait_for(self.acp.request('initialize', {
            'protocolVersion': 1, 'clientCapabilities': {},
            'clientInfo': {'name': 'common_agent_bridge', 'version': '1.0.0'},
        }), 8)
        capabilities = init.get('agentCapabilities', {})
        if init.get('protocolVersion') != 1 or not isinstance(capabilities, dict):
            raise AdapterError('protocol_error')
        self.capabilities = capabilities

    async def _prompt(self, session, prompt, progress):
        chunks = []
        size = 0
        running = False
        next_preview = 0

        async def update(params):
            nonlocal size, running, next_preview
            if params.get('sessionId') != session:
                return
            event = params['update']
            kind = event.get('sessionUpdate')
            if kind not in ('agent_message_chunk', 'agent_thought_chunk', 'tool_call', 'tool_call_update'):
                return
            if kind in ('tool_call', 'tool_call_update') and event.get('status') in ('in_progress', 'completed'):
                raise AdapterError('permission_denied', ambiguous=True)
            if not running:
                await progress('running', session, None)
                running = True
            if kind != 'agent_message_chunk':
                return
            content = event.get('content')
            if not isinstance(content, dict):
                raise AdapterError('protocol_error', ambiguous=True)
            if content.get('type') != 'text':
                return
            text = content.get('text')
            if not isinstance(text, str):
                raise AdapterError('protocol_error', ambiguous=True)
            size += len(text.encode('utf-8'))
            if size > MAX_RESPONSE_BYTES:
                raise AdapterError('output_limit')
            chunks.append(text)
            if time.monotonic() >= next_preview:
                await progress('generating', session, ''.join(chunks)[:1024])
                next_preview = time.monotonic() + 0.4

        async def deny_permission():
            await progress('awaiting_approval', session, None)
            raise AdapterError('permission_denied')

        try:
            result = await self.acp.request('session/prompt', {
                'sessionId': session, 'prompt': [{'type': 'text', 'text': prompt}],
            }, update, deny_permission)
        except (asyncio.CancelledError, AdapterError):
            try:
                await asyncio.wait_for(self.acp.send(method='session/cancel', params={'sessionId': session}), 2)
            except (OSError, asyncio.TimeoutError):
                pass
            finally:
                await self.close()
            raise
        if result.get('stopReason') == 'cancelled':
            raise AdapterError('cancelled')
        reply = ''.join(chunks).strip()
        if result.get('stopReason') != 'end_turn' or not running or not reply:
            raise AdapterError('turn_failed')
        return reply

    async def _session(self, workspace, conversation_id):
        if conversation_id and self.session_id == conversation_id:
            return conversation_id
        params = {'cwd': str(workspace), 'mcpServers': []}
        if conversation_id:
            if not self.capabilities.get('loadSession'):
                raise AdapterError('attach_failed')
            await self.acp.request('session/load', dict(params, sessionId=conversation_id))
            self.session_id = conversation_id
        else:
            result = await self.acp.request('session/new', params)
            self.session_id = result.get('sessionId')
        if not isinstance(self.session_id, str) or not self.session_id:
            raise AdapterError('protocol_error')
        return self.session_id

    async def close(self):
        acp = self.acp
        self.acp = None
        self.session_id = None
        if acp:
            await acp.close()
