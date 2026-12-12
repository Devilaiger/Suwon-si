"""Managed GitHub Copilot CLI turns over its documented ACP interface."""
import asyncio
from pathlib import Path

from .acp import ACPError, ManagedACP
from .base import AdapterError, Runtime, provider_env


FLAGS = (
    '--acp', '--stdio', '--no-auto-update', '--no-custom-instructions', '--no-experimental',
    '--available-tools=common_text_only', '--disable-builtin-mcps',
    '--disable-mcp-server=computer-use', '--sync-session=off',
)


def copilot_env(profile=None):
    home = (profile or Path.home() / '.common-copilot').absolute()
    if home.resolve() != home.parent.resolve() / home.name:
        raise ValueError('The Common Copilot CLI profile has moved.')
    home.mkdir(parents=True, exist_ok=True)
    return dict(provider_env(), COPILOT_HOME=str(home), COPILOT_MCP_TOOL_CACHE='false')


class CopilotCLI(ManagedACP):
    def __init__(self, executable, *, profile=None):
        super().__init__(executable)
        self.profile = profile
        self.ready_session = None

    async def probe(self, mode, workspace):
        supported = dict.fromkeys(('discover', 'availability', 'health', 'shutdown'), 'supported')
        if mode != 'managed':
            return Runtime('unsupported', supported)
        try:
            await self._connect(workspace)
            # This checks sign-in without submitting a model prompt. Use this
            # session for the first turn if the worker has no saved session.
            self.ready_session = await asyncio.wait_for(self._session(workspace, None), 15)
        except ACPError as error:
            await self.close()
            status = 'unauthenticated' if error.rpc_code == -32000 else 'unavailable'
            return Runtime(status, dict(supported, authentication='unavailable', trigger='unavailable'))
        except (AdapterError, OSError, ValueError, asyncio.TimeoutError):
            await self.close()
            return Runtime('unavailable', dict(supported, trigger='unavailable'))
        supported.update(dict.fromkeys(('authentication', 'create', 'trigger', 'stream', 'permissions', 'cancel'), 'supported'))
        if self.capabilities.get('loadSession'):
            supported['resume'] = supported['recover'] = 'supported'
        return Runtime('listening', supported)

    async def _connect(self, workspace):
        if self.acp and self.acp.process.returncode is None:
            return
        await self._initialize(workspace, FLAGS, env=copilot_env(self.profile))

    async def turn(self, workspace, mode, conversation_id, prompt, progress):
        if mode != 'managed':
            raise AdapterError('attach_failed')
        try:
            await self._connect(workspace)
            ready, self.ready_session = self.ready_session, None
            if ready and conversation_id is None:
                session = ready
            else:
                session = await asyncio.wait_for(self._session(workspace, conversation_id), 15)
        except ACPError as error:
            await self.close()
            if error.rpc_code == -32000:
                raise AdapterError('authentication_required') from None
            raise AdapterError('attach_failed' if conversation_id else 'provider_unavailable') from None
        except (OSError, ValueError, asyncio.TimeoutError):
            await self.close()
            raise AdapterError('provider_unavailable') from None
        except AdapterError:
            await self.close()
            raise
        return await self._prompt(session, prompt, progress)

    async def close(self):
        self.ready_session = None
        await super().close()
