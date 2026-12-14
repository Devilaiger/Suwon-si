"""Supervision of the built-in engine child process.

The engine runs as a private child of the Suwon-si backend. It is started on
demand, bound to one authorized workspace and one credential scope, and is
terminated with the backend. The backend owns the executable, the configuration
and the process tree.
"""

from __future__ import annotations

import asyncio
import os
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional

from agent_bridge.adapters.base import provider_env

from .protocol import SdkConnection

#: Tail of the engine's diagnostic output kept for the operator's error report.
STDERR_TAIL_BYTES = 16 * 1024


def repo_root() -> Path:
    """Return the Suwon-si repository root."""
    return Path(__file__).resolve().parents[2]


def resolve_engine_root() -> Path:
    """Locate the bundled engine.

    The installed desktop app ships the engine inside its own package. The
    development checkout keeps it in ``third_party/deepseek-harness``. The
    override exists so a packaged build can be pointed at a staged engine.
    """
    override = os.environ.get('SUWON_ENGINE_ROOT')
    if override:
        return Path(override).resolve()
    root = repo_root()
    bundled = root / 'third_party' / 'deepseek-harness'
    if bundled.is_dir():
        return bundled
    packaged = root / 'engine'
    if packaged.is_dir():
        return packaged
    raise FileNotFoundError(
        'The built-in engine was not found. Expected it under third_party/'
        'deepseek-harness or next to the application, or set SUWON_ENGINE_ROOT.')


@dataclass
class EngineLaunch:
    """Everything needed to start one engine instance."""

    #: Workspace the engine is confined to. The engine process runs with this
    #: as its working directory.
    workspace: Path
    #: Engine data directory (sessions, checkpoints). Under Suwon-si control.
    home: Path
    #: Composition overlay that adds Suwon-si's provider rows and policy.
    patch_path: Optional[Path] = None
    #: Profile the engine composes.
    profile: str = 'sdk'
    #: Model secret name and value pairs placed in the engine environment.
    credentials: Dict[str, str] = field(default_factory=dict)
    #: Extra engine environment.
    extra_env: Dict[str, str] = field(default_factory=dict)


class EngineProcess:
    """One engine child process and its SDK connection."""

    def __init__(self, launch: EngineLaunch, on_notification=None, on_server_request=None):
        self.launch = launch
        self._on_notification = on_notification
        self._on_server_request = on_server_request
        self.process: Optional[asyncio.subprocess.Process] = None
        self.connection: Optional[SdkConnection] = None
        self._stderr_tail: List[str] = []
        self._stderr_task: Optional[asyncio.Task] = None

    @property
    def stderr_tail(self) -> str:
        """The retained tail of the engine's diagnostics."""
        return ''.join(self._stderr_tail)[-STDERR_TAIL_BYTES:]

    def _command(self) -> List[str]:
        root = resolve_engine_root()
        built = root / 'apps' / 'cli' / 'lib' / 'bin.js'
        if built.is_file():
            argv = [os.environ.get('SUWON_NODE', 'node'), str(built)]
        else:
            # The engine runs from the authorized workspace, so the loader and
            # the entry point are named by absolute path: Node resolves a
            # bare specifier against the working directory, not the script.
            loader = root / 'node_modules' / 'tsx' / 'dist' / 'esm' / 'index.mjs'
            argv = [os.environ.get('SUWON_NODE', 'node'), '--import', loader.as_uri(),
                    str(root / 'apps' / 'cli' / 'src' / 'bin.ts')]
        argv += ['--profile', self.launch.profile]
        if self.launch.patch_path:
            argv += ['--patch', str(self.launch.patch_path)]
        return argv

    def _environment(self) -> Dict[str, str]:
        env = provider_env()
        env['DSH_HOME'] = str(self.launch.home)
        env.update(self.launch.extra_env)
        env.update(self.launch.credentials)
        # The engine must not inherit the backend's own secrets.
        for name in ('OPENAI_API_KEY', 'ANTHROPIC_API_KEY', 'DEEPSEEK_API_KEY',
                     'DEEPSEEK_BASE_URL', 'AZURE_OPENAI_API_KEY'):
            env.pop(name, None)
        return env

    async def start(self) -> SdkConnection:
        """Start the engine and begin reading its wire."""
        self.launch.home.mkdir(parents=True, exist_ok=True)
        self.launch.workspace.mkdir(parents=True, exist_ok=True)
        self.process = await asyncio.create_subprocess_exec(
            *self._command(),
            cwd=str(self.launch.workspace),
            env=self._environment(),
            stdin=asyncio.subprocess.PIPE,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
            # A private process group so a stop reaches the engine's own
            # children instead of leaving them behind.
            creationflags=getattr(asyncio.subprocess, 'CREATE_NEW_PROCESS_GROUP', 0)
            if sys.platform == 'win32' else 0,
        )
        self._stderr_task = asyncio.create_task(self._drain_stderr())
        self.connection = SdkConnection(
            self.process.stdout,
            self.process.stdin,
            on_server_request=self._on_server_request,
            on_notification=self._on_notification,
        )
        await self.connection.start()
        return self.connection

    async def _drain_stderr(self) -> None:
        assert self.process and self.process.stderr
        while True:
            line = await self.process.stderr.readline()
            if not line:
                break
            text = line.decode('utf-8', 'replace')
            self._stderr_tail.append(text)
            if sum(len(part) for part in self._stderr_tail) > STDERR_TAIL_BYTES * 2:
                self._stderr_tail = self._stderr_tail[-64:]

    async def stop(self, grace_seconds: float = 5.0) -> Optional[int]:
        """Stop the engine and its children.

        The engine is asked to shut down first. A process that ignores the
        request is terminated, and one that ignores termination is killed.
        The return value is the exit code, or None when the engine was never
        started.
        """
        if self.process is None:
            return None
        if self.connection is not None:
            # The engine closes its transport as it exits, so the reply to
            # shutdown may never arrive. The request is sent and the process
            # exit is the evidence.
            try:
                await asyncio.wait_for(self.connection.request('shutdown'), 2)
            except Exception:
                pass
            await self.connection.close()
        if self.process.returncode is None:
            try:
                await asyncio.wait_for(self.process.wait(), grace_seconds)
            except asyncio.TimeoutError:
                try:
                    self.process.terminate()
                except ProcessLookupError:
                    pass
                else:
                    try:
                        await asyncio.wait_for(self.process.wait(), grace_seconds)
                    except asyncio.TimeoutError:
                        self.process.kill()
                        await self.process.wait()
        if self._stderr_task and not self._stderr_task.done():
            self._stderr_task.cancel()
            try:
                await self._stderr_task
            except (asyncio.CancelledError, Exception):
                pass
        return self.process.returncode
