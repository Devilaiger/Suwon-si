"""Provider-independent execution surface consumed by the bridge."""
from dataclasses import dataclass, field
import asyncio
import os
from pathlib import Path
from typing import Awaitable, Callable, Literal, Protocol


Capability = Literal['supported', 'unsupported', 'unavailable']
OPERATIONS = (
    'discover', 'availability', 'authentication', 'list_sessions', 'attach', 'create', 'resume',
    'trigger', 'stream', 'permissions', 'cancel', 'health', 'recover', 'shutdown',
)
Progress = Callable[[str, str | None, str | None], Awaitable[None]]


@dataclass(frozen=True)
class Runtime:
    status: str
    capabilities: dict[str, Capability] = field(default_factory=dict)

    def __post_init__(self):
        capabilities = dict.fromkeys(OPERATIONS, 'unsupported')
        capabilities.update(self.capabilities)
        object.__setattr__(self, 'capabilities', capabilities)


class AdapterError(Exception):
    def __init__(self, code, *, ambiguous=False):
        self.code = code
        self.ambiguous = ambiguous
        super().__init__(code)


class Adapter(Protocol):
    async def probe(self, mode: str, workspace: Path) -> Runtime: ...
    async def turn(self, workspace: Path, mode: str, conversation_id: str | None, prompt: str,
                   progress: Progress) -> str: ...
    async def close(self) -> None: ...


def provider_path(value):
    candidate = Path(value)
    if not candidate.is_absolute():
        raise ValueError('Executable must be an absolute path')
    return candidate.resolve()


def provider_env():
    keys = (
        'PATH', 'SystemRoot', 'WINDIR', 'COMSPEC', 'PATHEXT', 'TEMP', 'TMP', 'TMPDIR',
        'USERPROFILE', 'HOME', 'APPDATA', 'LOCALAPPDATA', 'PROGRAMDATA', 'XDG_CONFIG_HOME',
        'XDG_DATA_HOME', 'XDG_RUNTIME_DIR', 'CODEX_HOME', 'LANG',
    )
    return {key: os.environ[key] for key in keys if key in os.environ}


async def stop(process):
    if process.returncode is not None:
        return
    try:
        process.terminate()
    except ProcessLookupError:
        return
    try:
        await asyncio.wait_for(process.wait(), 5)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
