"""Antigravity CLI ACP sessions, separate from the standalone IDE."""
import asyncio
import json
import os
from pathlib import Path

from .acp import ACPError, ManagedACP
from .base import AdapterError, Runtime


DENY = frozenset(f'{action}(*)' for action in (
    'command', 'unsandboxed', 'read_file', 'write_file', 'read_url', 'execute_url', 'mcp'))


class AntigravityCLI(ManagedACP):
    def __init__(self, executable, *, profile=None):
        super().__init__(executable)
        self.profile = profile

    def restricted_profile(self):
        profile = self.profile or os.environ.get('COMMON_AGY_PROFILE')
        if not profile or not Path(profile).is_absolute():
            return None
        try:
            root = Path(profile).resolve(strict=True)
            settings = root / 'antigravity-cli' / 'settings.json'
            with settings.open('rb') as config:
                contents = config.read(65537)
            if len(contents) > 65536:
                return None
            parsed = json.loads(contents)
            if (not DENY.issubset(parsed['permissions']['deny'])
                    or parsed.get('toolPermission') != 'strict'
                    or parsed.get('allowNonWorkspaceAccess') is not False):
                return None
            return root
        except (OSError, ValueError, TypeError, KeyError):
            return None

    async def probe(self, mode, workspace):
        advertised = {name: 'supported' for name in ('discover', 'availability', 'health', 'shutdown')}
        if mode != 'managed':
            return Runtime('unsupported', advertised)
        profile = self.restricted_profile()
        if profile is None:
            return Runtime('unavailable', dict(advertised, trigger='unavailable'))
        try:
            await self._connect(workspace, profile)
        except (OSError, asyncio.TimeoutError, AdapterError):
            await self.close()
            return Runtime('unavailable', dict(advertised, trigger='unavailable', authentication='unavailable'))
        advertised.update(dict.fromkeys(('create', 'trigger', 'stream', 'permissions', 'cancel'), 'supported'))
        advertised['authentication'] = 'unavailable'
        if self.capabilities.get('loadSession'):
            advertised['resume'] = advertised['recover'] = 'supported'
        return Runtime('listening', advertised)

    async def _connect(self, workspace, profile):
        if self.acp and self.acp.process.returncode is None:
            return
        await self._initialize(workspace, (
            'acp', '--gemini-dir', str(profile), '--include-default-customizations=false', '--sandbox'))

    async def turn(self, workspace, mode, conversation_id, prompt, progress):
        if mode != 'managed':
            raise AdapterError('attach_failed')
        profile = self.restricted_profile()
        if profile is None:
            raise AdapterError('permission_denied')
        try:
            await self._connect(workspace, profile)
            session = await self._session(workspace, conversation_id)
        except ACPError as error:
            if error.rpc_code == -32000:
                raise AdapterError('authentication_required') from None
            raise AdapterError('attach_failed' if conversation_id else 'provider_unavailable') from None
        except (OSError, asyncio.TimeoutError):
            await self.close()
            raise AdapterError('provider_unavailable') from None
        except AdapterError:
            await self.close()
            raise

        return await self._prompt(session, prompt, progress)
