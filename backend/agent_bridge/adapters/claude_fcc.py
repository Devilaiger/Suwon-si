"""Managed Claude Code sessions through the installed Free Claude Code launcher."""
import asyncio
import json
import os
from pathlib import Path
import re
import subprocess
import uuid

from .base import AdapterError, Runtime, provider_env, stop


MAX_EVENT_BYTES = 512 * 1024
MAX_RESPONSE_BYTES = 16384
FLAGS = ('--bare', '--print', '--verbose', '--output-format', 'stream-json',
         '--tools', '', '--strict-mcp-config', '--mcp-config', '{"mcpServers":{}}',
         '--disable-slash-commands', '--permission-mode', 'dontAsk')
WINDOWS_FLAGS = getattr(subprocess, 'CREATE_NO_WINDOW', 0)


class ClaudeFCC:
    def __init__(self, executable):
        self.executable = executable

    async def probe(self, mode, workspace):
        supported = dict.fromkeys(('discover', 'availability', 'health', 'shutdown'), 'supported')
        if mode != 'managed' or os.name != 'nt':
            return Runtime('unsupported', supported)
        try:
            process = await self._spawn(workspace, ('--version',))
            try:
                output, _ = await asyncio.wait_for(process.communicate(), 8)
            finally:
                await self._stop(process)
        except (OSError, ValueError, asyncio.TimeoutError):
            return Runtime('unavailable', dict(supported, trigger='unavailable'))
        if process.returncode or not re.fullmatch(rb'[\d.]+ \(Claude Code\)\s*', output):
            return Runtime('unavailable', dict(supported, trigger='unavailable'))
        supported.update(dict.fromkeys(('create', 'resume', 'trigger', 'stream', 'cancel', 'recover'), 'supported'))
        # A successful launcher preflight does not authenticate the upstream model.
        return Runtime('listening', dict(supported, authentication='unavailable'))

    async def _spawn(self, workspace, args):
        profile = workspace / '.common-claude-profile'
        if profile.resolve() != workspace / profile.name:
            raise ValueError('The managed Claude profile has moved.')
        profile.mkdir(exist_ok=True)
        env = dict(provider_env(), CLAUDE_CONFIG_DIR=str(profile))
        return await asyncio.create_subprocess_exec(
            self.executable, *args, cwd=workspace, env=env, limit=MAX_EVENT_BYTES,
            stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.DEVNULL, creationflags=WINDOWS_FLAGS)

    async def turn(self, workspace, mode, conversation_id, prompt, progress):
        if mode != 'managed' or os.name != 'nt':
            raise AdapterError('attach_failed')
        args = FLAGS
        if conversation_id is not None:
            try:
                conversation_id = str(uuid.UUID(conversation_id))
            except ValueError:
                raise AdapterError('attach_failed') from None
            args += ('--resume', conversation_id)
        try:
            process = await self._spawn(workspace, args)
        except (OSError, ValueError):
            raise AdapterError('provider_unavailable') from None
        try:
            process.stdin.write(prompt.encode('utf-8'))
            await process.stdin.drain()
            process.stdin.close()
            return await self._stream(process, conversation_id, progress)
        except OSError:
            raise AdapterError('interrupted', ambiguous=True) from None
        finally:
            await self._stop(process)

    async def _stream(self, process, conversation_id, progress):
        session = reply = None
        while True:
            try:
                line = await process.stdout.readline()
                if not line:
                    break
                event = json.loads(line)
                kind = event['type']
                if not isinstance(kind, str):
                    raise ValueError()
                if kind == 'system' and event.get('subtype') == 'init':
                    if session or event['tools'] or event['mcp_servers']:
                        raise AdapterError('permission_denied', ambiguous=True)
                    session = str(uuid.UUID(event['session_id']))
                    if conversation_id and session != conversation_id:
                        raise AdapterError('attach_failed', ambiguous=True)
                    await progress('running', session, None)
                elif kind == 'assistant':
                    for item in event['message']['content']:
                        if item['type'] == 'tool_use':
                            raise AdapterError('permission_denied', ambiguous=True)
                        if session and item['type'] == 'text':
                            await progress('generating', session, item['text'][:1024])
                elif kind == 'result':
                    if event.get('is_error') or event.get('subtype') != 'success':
                        raise AdapterError('turn_failed')
                    if not session or event['session_id'] != session or reply is not None:
                        raise ValueError()
                    reply = event['result'].strip()
                    if len(reply.encode('utf-8')) > MAX_RESPONSE_BYTES:
                        raise AdapterError('output_limit')
            except (UnicodeError, ValueError, TypeError, KeyError, AttributeError):
                raise AdapterError('protocol_error', ambiguous=True) from None
        if await process.wait() != 0 or not reply:
            code = 'attach_failed' if conversation_id and not session else 'turn_failed'
            raise AdapterError(code, ambiguous=bool(session))
        return reply

    async def _stop(self, process):
        if process.returncode is not None:
            return
        try:
            # The FCC launcher supervises a separate Claude process on Windows.
            taskkill = Path(os.environ.get('SystemRoot', r'C:\Windows')) / 'System32' / 'taskkill.exe'
            killer = await asyncio.create_subprocess_exec(
                taskkill, '/PID', str(process.pid), '/T', '/F', creationflags=WINDOWS_FLAGS,
                stdout=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.DEVNULL)
            try:
                await asyncio.wait_for(killer.wait(), 5)
            finally:
                await stop(killer)
        except (OSError, asyncio.TimeoutError):
            pass
        finally:
            await stop(process)

    async def close(self):
        pass
