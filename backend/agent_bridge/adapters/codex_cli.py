"""Codex non-interactive managed sessions using the documented JSONL CLI."""
import asyncio
import json
import logging
import tempfile
import uuid
from pathlib import Path

from .base import AdapterError, Runtime, provider_env, stop


LOG = logging.getLogger(__name__)
MAX_RESPONSE_BYTES = 16384
MAX_EVENT_BYTES = 512 * 1024
BLOCKED_ITEMS = {'command_execution', 'file_change', 'mcp_tool_call', 'web_search',
                 'collab_tool_call', 'dynamic_tool_call'}
SWITCHES = ('shell_tool', 'unified_exec', 'hooks', 'plugins', 'multi_agent',
            'multi_agent_v2', 'apps', 'code_mode')


class CodexCLI:
    def __init__(self, executable, *, standalone_workspace=False):
        self.executable = executable
        self.standalone_workspace = standalone_workspace

    async def probe(self, mode, workspace):
        capabilities = {name: 'supported' for name in (
            'discover', 'availability', 'authentication', 'create', 'resume',
            'trigger', 'stream', 'cancel', 'health', 'recover', 'shutdown')}
        if mode != 'managed':
            return Runtime('unsupported', capabilities)
        try:
            process = await asyncio.create_subprocess_exec(
                self.executable, 'login', 'status', cwd=workspace, stdout=asyncio.subprocess.DEVNULL,
                stderr=asyncio.subprocess.DEVNULL, env=provider_env())
            try:
                exit_code = await asyncio.wait_for(process.wait(), 8)
            finally:
                await stop(process)
        except (OSError, asyncio.TimeoutError):
            return Runtime('unavailable', {key: 'unavailable' for key in capabilities})
        if exit_code:
            capabilities['authentication'] = 'unavailable'
            capabilities['trigger'] = 'unavailable'
            return Runtime('unauthenticated', capabilities)
        return Runtime('listening', capabilities)

    async def turn(self, workspace, mode, conversation_id, prompt, progress):
        if mode != 'managed':
            raise AdapterError('attach_failed')
        with tempfile.TemporaryDirectory(prefix='common-codex-turn-') as directory:
            output = Path(directory) / 'reply.txt'
            flags = [str(self.executable), 'exec', '--json', '--sandbox', 'read-only',
                     '--ignore-user-config', '-c', 'approval_policy="never"', '-c', 'web_search="disabled"',
                     '-C', str(workspace), '--output-last-message', str(output)]
            if self.standalone_workspace:
                flags.append('--skip-git-repo-check')
            for switch in SWITCHES:
                flags.extend(('--disable', switch))
            if conversation_id:
                try:
                    conversation_id = str(uuid.UUID(conversation_id))
                except ValueError:
                    raise AdapterError('attach_failed') from None
                flags.extend(('resume', conversation_id))
            try:
                process = await asyncio.create_subprocess_exec(
                    *flags, '-', cwd=workspace, stdin=asyncio.subprocess.PIPE,
                    stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
                    env=provider_env(), limit=MAX_EVENT_BYTES)
            except OSError as error:
                LOG.warning('Codex process creation failed (errno=%s, winerror=%s)',
                            error.errno, getattr(error, 'winerror', None))
                raise AdapterError('provider_unavailable') from None
            try:
                process.stdin.write(prompt.encode('utf-8'))
                await process.stdin.drain()
                process.stdin.close()
                await self._stream(process, conversation_id, progress)
                if await process.wait() != 0:
                    raise AdapterError('turn_failed')
                try:
                    with output.open('rb') as reply:
                        raw = reply.read(MAX_RESPONSE_BYTES + 1)
                except OSError:
                    raise AdapterError('protocol_error') from None
                if len(raw) > MAX_RESPONSE_BYTES:
                    raise AdapterError('output_limit')
                try:
                    final = raw.decode('utf-8').strip()
                except UnicodeError:
                    raise AdapterError('protocol_error') from None
                if not final:
                    raise AdapterError('protocol_error')
                return final
            except OSError:
                raise AdapterError('interrupted', ambiguous=True) from None
            finally:
                await stop(process)

    async def _stream(self, process, conversation_id, progress):
        session_id = None
        started = generating = complete = False
        while True:
            try:
                line = await process.stdout.readline()
                if not line:
                    if not complete:
                        raise AdapterError('interrupted', ambiguous=True)
                    return
                event = json.loads(line)
                kind = event['type']
                if not isinstance(kind, str):
                    raise ValueError()
            except (UnicodeError, ValueError, TypeError, KeyError):
                raise AdapterError('protocol_error', ambiguous=True) from None
            if kind == 'thread.started':
                try:
                    session_id = str(uuid.UUID(event['thread_id']))
                except (KeyError, ValueError, TypeError):
                    raise AdapterError('protocol_error', ambiguous=True) from None
                if conversation_id and session_id != conversation_id:
                    raise AdapterError('attach_failed', ambiguous=True)
            elif kind == 'turn.started':
                if not session_id:
                    raise AdapterError('protocol_error', ambiguous=True)
                await progress('running', session_id, None)
                started = True
            elif kind.startswith('item.'):
                item = event.get('item')
                if not isinstance(item, dict) or not isinstance(item.get('type'), str):
                    raise AdapterError('protocol_error', ambiguous=True)
                item_type = item['type']
                if item_type in BLOCKED_ITEMS:
                    raise AdapterError('permission_denied', ambiguous=True)
                if item_type == 'agent_message' and started and not generating:
                    text = item.get('text', '')
                    await progress('generating', session_id, text[:1024] if isinstance(text, str) else None)
                    generating = True
            elif kind == 'turn.completed':
                complete = started
            elif kind == 'turn.failed':
                raise AdapterError('turn_failed')

    async def close(self):
        pass
