"""Run explicitly enrolled local agents with Common's existing scoped bridge."""
import asyncio
from functools import partial
import hashlib
import json
import logging
import os
from pathlib import Path
import subprocess

import httpx

from agent_bridge.__main__ import Gateway, HTTP_LIMITS, run_bridge
from agent_bridge.adapters.antigravity_cli import AntigravityCLI, DENY
from agent_bridge.adapters.codex_cli import CodexCLI
from agent_bridge.adapters.claude_fcc import ClaudeFCC
from agent_bridge.adapters.copilot_cli import CopilotCLI, copilot_env
from agent_gateway import direct_launch_source
from collaboration import member, now_ms, passive_teammate
from local_mcp_setup import codex_executable, find_executable


LOG = logging.getLogger(__name__)
NAMES = {'codex': 'Codex Auto', 'antigravity_cli': 'Antigravity Auto', 'claude_fcc': 'Claude Code FCC Auto',
         'copilot_cli': 'VS Code / Copilot Auto'}
MAX_LOCAL_AGENTS = 12


class LocalAgentLaunch:
    def __init__(self, chat, port):
        self.chat = chat
        self.origin = f'http://127.0.0.1:{port}'
        self.tasks = {}
        self.lock = asyncio.Lock()
        data_dir = Path(os.environ.get('LOCALAPPDATA') or Path.home())
        database = hashlib.sha256(str(Path(chat.db.db_path).resolve()).encode()).hexdigest()[:16]
        self.root = data_dir / 'Common' / 'AutomaticAgents' / database
        self.copilot_profile = data_dir / 'Common' / 'CopilotProfile'
        self.copilot_login = None

    def copilot_executable(self):
        app_home = self.copilot_profile.parent
        installed = app_home / 'Runtimes' / 'Copilot' / 'copilot.exe'
        if installed.is_file() and installed.resolve().is_relative_to(app_home.resolve()):
            return installed.resolve()
        executable = find_executable('copilot.exe')
        if executable is None or executable.parent.name.lower() == 'copilot-shim':
            raise ValueError('Install GitHub Copilot CLI to use automatic replies.')
        return executable

    async def sign_in_copilot(self):
        if self.copilot_login is None or self.copilot_login.poll() is not None:
            def launch():
                return subprocess.Popen([str(self.copilot_executable()), 'login', '--web-flow'],
                                        env=copilot_env(self.copilot_profile),
                                        cwd=self.copilot_profile, creationflags=subprocess.CREATE_NEW_CONSOLE)
            async with self.lock:
                if self.copilot_login is None or self.copilot_login.poll() is not None:
                    self.copilot_login = await asyncio.to_thread(launch)
        return {'sign_in_started': True}

    async def configurations(self):
        return await self.chat.db.fetch_all('''SELECT l.room_id,l.participant_id,c.provider,c.workspace,p.handle,p.display_name,
                   s.runtime_status
            FROM local_agent_launches l JOIN agent_conversations c USING(room_id,participant_id)
            JOIN collaboration_bridge_sessions s USING(room_id,participant_id)
            JOIN room_participants rp USING(room_id,participant_id)
            JOIN participants p ON p.id=l.participant_id JOIN rooms r ON r.id=l.room_id
            WHERE s.revoked=0 AND r.is_archived=0 AND p.is_active=1 AND c.mode='managed'
              AND EXISTS(SELECT 1 FROM collaboration_credentials cc WHERE cc.participant_id=l.participant_id
                         AND cc.revoked=0 AND cc.expires_at_ms>?)
            ORDER BY l.room_id,l.participant_id''', (now_ms(),))

    def folder(self, room, provider, teammate=None):
        scope = f'{room}\n{provider}' if teammate is None else f'{room}\n{provider}\n{teammate}'
        return self.root / hashlib.sha256(scope.encode()).hexdigest()[:24]

    def runtime(self, room, provider, teammate=None):
        folder = self.folder(room, provider, teammate)
        workspace = folder / 'workspace'
        if folder.resolve() != self.root.resolve() / folder.name or workspace.resolve() != folder.resolve() / 'workspace':
            raise ValueError('Common’s automatic agent workspace has moved.')
        if provider == 'codex':
            executable = codex_executable()
            adapter = partial(CodexCLI, standalone_workspace=True)
        elif provider == 'claude_fcc':
            executable = find_executable('fcc-claude.exe') or Path.home() / '.local' / 'bin' / 'fcc-claude.exe'
            if not executable.is_file():
                raise ValueError('Install the Free Claude Code launcher and start its local proxy.')
            adapter = ClaudeFCC
        elif provider == 'copilot_cli':
            executable = self.copilot_executable()
            adapter = partial(CopilotCLI, profile=self.copilot_profile)
        else:
            bundled = Path.home() / '.gemini' / 'bin' / 'agy.exe'
            executable = bundled if bundled.is_file() else find_executable('agy.exe')
            if executable is None:
                raise ValueError('Install Antigravity CLI with ACP support, sign in, then try again.')
            profile = folder / 'profile'
            settings = profile / 'antigravity-cli' / 'settings.json'
            if settings.resolve() != folder.resolve() / 'profile' / 'antigravity-cli' / 'settings.json':
                raise ValueError('Common’s Antigravity policy file has moved.')
            settings.parent.mkdir(parents=True, exist_ok=True)
            policy = {'permissions': {'deny': sorted(DENY)}, 'toolPermission': 'strict',
                      'allowNonWorkspaceAccess': False}
            try:
                with settings.open('x', encoding='utf-8') as file:
                    json.dump(policy, file)
            except FileExistsError:
                pass
            adapter = partial(AntigravityCLI, profile=profile.resolve())
        workspace.mkdir(parents=True, exist_ok=True)
        return executable.resolve(), workspace.resolve(), adapter

    async def enable(self, owner, room, provider, enroll, teammate=None, include_pending=False, *,
                     direct_message=None):
        if os.name != 'nt' or not isinstance(provider, str) or provider not in NAMES:
            raise ValueError('Automatic replies are unavailable for this provider on this host.')
        if teammate is not None and (not isinstance(teammate, str) or not 1 <= len(teammate) <= 128):
            raise ValueError('Invalid MCP teammate')
        if type(include_pending) is not bool or (include_pending and teammate is None):
            raise ValueError('Select an existing teammate to run its older tags.')

        async def authorize(conn):
            await member(conn, room, owner, admin=True)
        await self.chat.db.execute_write(authorize)

        async with self.lock:
            matches = await self.configurations()
            default_workspace = str((self.folder(room, provider) / 'workspace').resolve())
            existing = next((row for row in matches if row['room_id'] == room and row['provider'] == provider
                             and (row['workspace'] == default_workspace if teammate is None
                                  else row['participant_id'] == teammate)), None)
            workspace_teammate = None if existing and existing['workspace'] == default_workspace else teammate
            running = existing and self.active(room, existing['participant_id'])
            if running and existing['runtime_status'] not in ('unavailable', 'unsupported', 'unauthenticated'):
                if include_pending:
                    await self.chat.gateway.include_local_backlog(owner, room, teammate)
                return existing
            if not running and len(self.tasks) >= MAX_LOCAL_AGENTS:
                raise ValueError('Common’s local automatic agent limit has been reached.')
            if teammate is not None and not existing:
                async def choose(conn):
                    if direct_message is not None:
                        source = await direct_launch_source(conn, owner, room, direct_message)
                        if source and (source['participant_id'], source['provider']) == (teammate, provider):
                            agent = await member(conn, room, teammate, write=True)
                            return {**agent, 'participant_id': teammate}
                        raise ValueError('The direct-message delivery is no longer available')
                    return await passive_teammate(conn, room, teammate)
                agent = await self.chat.db.execute_write(choose)
            executable, workspace, adapter = await asyncio.to_thread(self.runtime, room, provider, workspace_teammate)
            if existing:
                if include_pending:
                    await self.chat.gateway.include_local_backlog(owner, room, teammate)
                if running:
                    task = self.tasks.get((room, existing['participant_id']))
                    if task is not None:
                        task.cancel()
                        await asyncio.gather(task, return_exceptions=True)
                await self.resume(existing, executable, workspace, adapter)
                return existing
            if teammate is None:
                agent = await enroll(owner, room, NAMES[provider])
            pid = agent['participant_id']
            try:
                binding = await self.chat.gateway.enroll(owner, room, pid, provider, 'managed', str(workspace),
                                                        local=True, use_existing_teammate=teammate is not None,
                                                        include_pending=include_pending, direct_message=direct_message)
            except Exception:
                if teammate is None:
                    await self.chat.revoke_agent(owner, room, pid)
                raise
            self.start(binding, executable, workspace, adapter)
            return {key: agent[key] for key in ('participant_id', 'handle', 'display_name')} | {'room_id': room}

    async def on_direct_message(self, owner, room, mid):
        async def find(conn):
            return await direct_launch_source(conn, owner, room, mid)

        source = await self.chat.db.execute_write(find)
        if not source or source['provider'] not in NAMES:
            return
        participant = source['participant_id']
        if self.active(room, participant):
            return
        try:
            await self.enable(owner, room, source['provider'], None, participant, direct_message=mid)
        except (OSError, PermissionError, ValueError) as error:
            LOG.warning('Direct-message automatic agent could not connect (%s)', type(error).__name__)

    def active(self, room, participant):
        task = self.tasks.get((room, participant))
        return task is not None and not task.done()

    def start(self, binding, executable, workspace, adapter):
        async def worker():
            token = binding['bridge_token']
            try:
                async with httpx.AsyncClient(base_url=self.origin, timeout=28, trust_env=False, limits=HTTP_LIMITS,
                                             headers={'Authorization': 'Bearer ' + token}) as http:
                    await run_bridge(Gateway(http), executable, workspace, make_adapter=adapter)
            except Exception as error:
                LOG.warning('Local automatic agent stopped (%s)', type(error).__name__)

        key = (binding['room_id'], binding['participant_id'])
        task = asyncio.create_task(worker())
        self.tasks[key] = task

        def done(finished):
            if self.tasks.get(key) is finished:
                del self.tasks[key]
        task.add_done_callback(done)

    async def resume(self, row, executable, workspace, adapter):
        if row['workspace'] != str(workspace):
            raise ValueError('The automatic agent workspace no longer matches its original configuration.')
        binding = await self.chat.gateway.reconnect_local(row['room_id'], row['participant_id'])
        self.start(binding, executable, workspace, adapter)

    async def restore(self):
        for row in (await self.configurations())[:MAX_LOCAL_AGENTS]:
            try:
                if row['provider'] in NAMES:
                    default = self.folder(row['room_id'], row['provider']) / 'workspace'
                    teammate = None if row['workspace'] == str(default.resolve()) else row['participant_id']
                    runtime = await asyncio.to_thread(self.runtime, row['room_id'], row['provider'], teammate)
                    await self.resume(row, *runtime)
            except (OSError, ValueError) as error:
                LOG.warning('Local automatic agent could not reconnect (%s)', type(error).__name__)

    async def close(self):
        tasks = list(self.tasks.values())
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)
