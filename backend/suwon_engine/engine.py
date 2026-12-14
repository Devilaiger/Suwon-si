"""Supervision of Suwon-si Harness runs against the built-in engine.

The backend is authoritative here. It decides whether a run may start, which
agent and provider it uses, which workspace it is confined to, who may approve
its tool calls, and when it stops. The engine performs the admitted run.

One engine instance serves one scope: one agent, one provider route, one
model, one authorized workspace. A different workspace or credential scope
gets its own instance, so nothing crosses a boundary the operator did not
authorize. Turns inside one instance are serialized.

Completion is established from committed engine events, not from the prompt
receipt. The prompt receipt is an enqueue acknowledgement; the run is complete
when the session's wait barrier returns and the root assistant message for
that turn has been committed.
"""

from __future__ import annotations

import asyncio
import hashlib
import json
import os
import uuid
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from collaboration import now_ms

from . import providers
from .patch import render_patch
from .processes import EngineLaunch, EngineProcess
from .protocol import SdkConnection
from .store import (ACTIVE_STATES, AWAITING_APPROVAL, CANCELLED, COMPLETED, EngineStore, FAILED,
                    QUEUED, RECOVERY_REQUIRED, RUNNING, SOLO_AGENT_PREFIX, new_id)

#: How long a tool approval may stay open before the request is refused.
APPROVAL_TIMEOUT_SECONDS = 120

#: Canonical hash of an empty argument set, used when the engine's request
#: carries no arguments of its own.
EMPTY_ARGS_SHA256 = hashlib.sha256(b'{}').hexdigest()

#: Tool names the engine may ask about that only read.
READ_ONLY_TOOLS = frozenset({
    'fs_read', 'fs_search', 'fs_list', 'read_file', 'list_files', 'search_files',
    'document_read', 'web_search', 'web_fetch',
})


def canonical_args(args: Dict[str, Any]) -> str:
    """Canonical JSON for an argument object, matching Common's rule."""
    return json.dumps(args, sort_keys=True, separators=(',', ':'), allow_nan=False)


def args_hash(args: Dict[str, Any]) -> str:
    """SHA-256 of the canonical argument form."""
    return hashlib.sha256(canonical_args(args).encode('utf-8')).hexdigest()


def risk_tier_for(tool_name: str) -> str:
    """Classify an engine tool request. Unknown tools are privileged."""
    if tool_name in READ_ONLY_TOOLS:
        return 'TIER_0_READ_SAFE'
    return 'TIER_2_PRIVILEGED'


@dataclass
class PendingApproval:
    """One engine approval request waiting for a decision."""

    tool_call_id: str
    run_id: str
    future: asyncio.Future
    outcome: str = 'cancelled'


@dataclass
class EngineHost:
    """One engine instance and the state it owns."""

    key: str
    owner_id: str
    agent_id: str
    scope: str
    room_id: Optional[str]
    provider: providers.ProviderRoute
    model_id: str
    workspace: Path
    home: Path
    process: Optional[EngineProcess] = None
    connection: Optional[SdkConnection] = None
    engine_session_id: str = ''
    events: Dict[str, List[dict]] = field(default_factory=dict)
    approvals: Dict[str, PendingApproval] = field(default_factory=dict)
    turn_lock: asyncio.Lock = field(default_factory=asyncio.Lock)
    fenced: bool = False

    def record(self, session_id: str, event: dict) -> None:
        self.events.setdefault(session_id, []).append(event)

    def root_messages(self, session_id: str) -> List[dict]:
        """Committed assistant messages for a session, newest last."""
        messages = []
        for event in self.events.get(session_id, []):
            if event.get('type') == 'assistant/message':
                messages.append(event)
        return messages

    def turn_failure(self, session_id: str) -> str:
        """The failure the engine reported for the last turn of a session."""
        for event in reversed(self.events.get(session_id, [])):
            if event.get('type') != 'turn/end':
                continue
            reason = (event.get('data') or {}).get('reason') or {}
            kind = reason.get('kind')
            if kind in (None, 'completed'):
                return ''
            if kind == 'error':
                error = reason.get('error') or {}
                if isinstance(error, dict):
                    return str(error.get('message') or error.get('code') or 'The model request failed')
                return str(error)
            return f'The turn ended as {kind}'
        return ''


class EngineSupervisor:
    """Owns every engine instance and run."""

    def __init__(self, db, data_root: Optional[Path] = None):
        self.db = db
        self.store = EngineStore(db)
        self.data_root = data_root or Path(db.db_path).resolve().parent.parent / 'engine'
        self._hosts: Dict[str, EngineHost] = {}
        self._pending_approvals: Dict[str, PendingApproval] = {}
        self._runs: Dict[str, str] = {}
        self._tasks: Dict[str, asyncio.Task] = {}
        self._admissions: Dict[str, asyncio.Lock] = {}

    # ── lifecycle ──────────────────────────────────────────────────────────

    async def start(self) -> None:
        """Nothing is started until a run needs an engine."""
        self.default_workspace.mkdir(parents=True, exist_ok=True)

    @property
    def default_workspace(self) -> Path:
        return (self.data_root / 'default-workspace').absolute()

    # ── hosts ──────────────────────────────────────────────────────────────

    @staticmethod
    def _host_key(owner_id: str, agent_id: str, scope: str, room_id: Optional[str]) -> str:
        return f'{owner_id}:{agent_id}:{scope}:{room_id or ""}'

    async def _host_for(self, owner_id: str, agent: Dict[str, Any], scope: str,
                        room_id: Optional[str], resume: bool,
                        session_id: Optional[str] = None) -> EngineHost:
        """Return the engine instance for a scope, starting one when needed."""
        key = self._host_key(owner_id, agent['id'], scope, room_id)
        provider = await self.store.get_provider(agent['provider_id'])
        if provider is None:
            raise LookupError('The agent\'s provider is not configured')
        problems = providers.validate_provider(provider)
        if problems:
            raise ValueError('; '.join(problems))
        if not provider.credential_ref and providers.requires_credential(provider.api):
            raise ValueError(
                f'{provider.display_name} needs a credential. Store one for this provider first.')

        workspace = Path(agent['workspace_path']).resolve()
        binding = None
        if session_id:
            binding = await self.store.get_session(session_id)
            if not binding or (binding['owner_id'], binding['agent_id'], binding['scope'], binding['room_id']) != (
                owner_id, agent['id'], scope, room_id
            ):
                raise ValueError('Unknown Harness session for this agent and workspace')
        elif resume:
            binding = await self.store.get_session_for_scope(owner_id, agent['id'], scope, room_id)
        if resume and binding is None:
            raise ValueError('This agent has no saved session to continue')
        if binding and (binding['provider_route'], binding['model_id'], Path(binding['workspace_path'])) != (
            provider.route, agent['model_id'], workspace
        ):
            raise ValueError('The saved session uses a different workspace or model. Start a new task.')
        engine_session_id = binding['engine_session_id'] if binding else f'suwon-{uuid.uuid4().hex}'
        existing = self._hosts.get(key)
        if existing is not None:
            if (resume and existing.engine_session_id == engine_session_id and not existing.fenced
                    and not existing.connection.closed.is_set()):
                return existing
            if await self._stop_host(existing) is None:
                raise RuntimeError('The previous engine did not confirm termination')
        home = (self.data_root / 'sessions' / owner_id / agent['id']).resolve()
        patch_path = home / 'composition.patch.yml'
        home.mkdir(parents=True, exist_ok=True)
        patch_path.write_text(self._composition(provider, workspace), encoding='utf-8')

        launch = EngineLaunch(
            workspace=workspace,
            home=home,
            patch_path=patch_path,
            profile=os.environ.get('SUWON_ENGINE_PROFILE', 'sdk'),
            credentials=self._credentials(provider),
        )
        # The host is created before the process so the wire handlers can
        # close over it. A handler installed after the connection started
        # would never see the engine's events.
        host = EngineHost(
            key=key, owner_id=owner_id, agent_id=agent['id'], scope=scope, room_id=room_id,
            provider=provider, model_id=agent['model_id'], workspace=workspace, home=home,
            process=None, connection=None, engine_session_id=engine_session_id,
        )
        process = EngineProcess(
            launch,
            on_notification=self._notification_handler(host),
            on_server_request=self._server_request_handler(host),
        )
        connection = await process.start()
        host.process = process
        host.connection = connection
        self._hosts[key] = host

        try:
            await asyncio.wait_for(connection.request('initialize', {
                'cwd': workspace.as_posix(),
                'provider': provider.route,
                'model': agent['model_id'],
                'approvalRequests': True,
                'capabilities': {'userQuestions': False},
            }), 60)
            if binding is not None:
                await asyncio.wait_for(connection.request('session/resume', {'sessionId': engine_session_id}), 60)
        except (Exception, asyncio.CancelledError):
            await self._stop_host(host)
            raise
        return host

    def _credentials(self, provider: providers.ProviderRoute) -> Dict[str, str]:
        """Resolve one provider's secret for the engine environment.

        The secret is read from the OS credential store by reference. It is
        placed in the engine process environment only; the engine's tool
        subprocesses are confined separately.

        A local runtime that does not check the key still needs one, because
        the engine's OpenAI-compatible client refuses to send a request
        without an API key or an Authorization header. It receives a
        placeholder, never an operator's secret.
        """
        reference = provider.credential_ref
        if not reference:
            if providers.requires_credential(provider.api):
                return {}
            return {provider.credential_env: providers.LOCAL_PLACEHOLDER_CREDENTIAL}
        try:
            from mcp_credentials import load_llm
            secret = load_llm(reference)
        except Exception:
            return {}
        if not secret:
            return {}
        return {provider.credential_env: secret}

    def _composition(self, provider: providers.ProviderRoute, workspace: Path) -> str:
        """Render the engine composition overlay for this scope."""
        operations = [
            providers.provider_patch_operation([provider]),
            {
                'id': 'sandbox-policy',
                'config': {
                    'mode': 'workspace-write',
                    'workspaceRoot': workspace.as_posix(),
                },
            },
        ]
        return render_patch(operations)

    async def _stop_host(self, host: EngineHost) -> Optional[int]:
        host.fenced = True
        for approval in list(host.approvals.values()):
            if not approval.future.done():
                approval.future.set_result('cancelled')
        host.approvals.clear()
        try:
            exit_code = await host.process.stop()
        except OSError:
            exit_code = None
        if exit_code is not None:
            self._hosts.pop(host.key, None)
        return exit_code

    # ── events ─────────────────────────────────────────────────────────────

    def _notification_handler(self, host: EngineHost):
        def handle(method: str, params: dict) -> None:
            if method == 'session.event':
                event = params.get('event') or {}
                host.record(params.get('sessionId') or '', event)
        return handle

    def _server_request_handler(self, host: EngineHost):
        async def handle(method: str, params: dict) -> Any:
            if method == 'approval/request':
                return await self._handle_approval(host, params)
            if method == 'user-question/ask':
                # No interactive surface is attached to the engine yet.
                return {'cancelled': True}
            return {}
        return handle

    async def _handle_approval(self, host: EngineHost, params: dict) -> Dict[str, str]:
        """Bridge one engine approval request to Suwon-si's approval record."""
        session_id = params.get('sessionId') or ''
        tool_name = params.get('toolName') or 'unknown'
        run_id = self._runs.get(self._run_key(host, session_id))
        tool_call_id = new_id()
        arguments: Dict[str, Any] = {}
        bound = 0
        await self.db.execute_write(
            '''INSERT INTO harness_tool_calls
               (id, run_id, call_id, tool_name, risk_tier, state, args_json, args_sha256,
                args_bound, reason, requested_at_ms)
               VALUES (?,?,?,?,?,?,?,?,?,?,?)''',
            (tool_call_id, run_id or None, params.get('callId'), tool_name,
             risk_tier_for(tool_name), AWAITING_APPROVAL, canonical_args(arguments),
             EMPTY_ARGS_SHA256, bound, params.get('reason'), now_ms()))

        approval = PendingApproval(tool_call_id=tool_call_id, run_id=run_id or '',
                                   future=asyncio.get_running_loop().create_future())
        self._pending_approvals[tool_call_id] = approval
        host.approvals[tool_call_id] = approval
        try:
            outcome = await asyncio.wait_for(approval.future, APPROVAL_TIMEOUT_SECONDS)
        except asyncio.TimeoutError:
            outcome = 'cancelled'
        finally:
            self._pending_approvals.pop(tool_call_id, None)
            host.approvals.pop(tool_call_id, None)

        state = 'COMPLETED' if outcome == 'allowed-once' else (
            'DENIED' if outcome == 'rejected' else 'CANCELLED')
        await self.db.execute_write(
            'UPDATE harness_tool_calls SET state=?, decided_at_ms=? WHERE id=?',
            (state, now_ms(), tool_call_id))
        return {'outcome': outcome}

    @staticmethod
    def _run_key(host: EngineHost, session_id: str) -> str:
        return f'{host.key}|{session_id}'

    async def decide_tool_call(self, tool_call_id: str, approver_id: str, approve: bool,
                               reason: Optional[str] = None) -> bool:
        """Record a human decision on one engine tool call."""
        row = await self.db.fetch_one(
            'SELECT id, run_id, args_sha256, state, args_bound FROM harness_tool_calls WHERE id=?',
            (tool_call_id,))
        if row is None or row['state'] != AWAITING_APPROVAL:
            return False
        approval = self._pending_approvals.get(tool_call_id)
        if approval is None:
            return False
        decision = 'APPROVED' if approve else 'DENIED'
        await self.db.execute_write(
            '''INSERT INTO harness_tool_approvals
               (id, tool_call_id, args_sha256, approver_id, decision, reason, decided_at_ms)
               VALUES (?,?,?,?,?,?,?)''',
            (new_id(), tool_call_id, row['args_sha256'], approver_id, decision, reason, now_ms()))
        if not approval.future.done():
            approval.future.set_result('allowed-once' if approve else 'rejected')
        return True

    # ── runs ───────────────────────────────────────────────────────────────

    async def start_run(self, owner_id: str, agent_id: str, prompt: str, *,
                        scope: str = 'STANDALONE', room_id: Optional[str] = None,
                        parent_message_id: Optional[str] = None,
                        caller_id: Optional[str] = None,
                        resume: bool = False, trace_id: Optional[str] = None,
                        session_id: Optional[str] = None) -> str:
        """Admit and start one run. Returns the run id."""
        if session_id and not resume:
            raise ValueError('A saved session can only be selected when continuing a run')
        if scope != 'STANDALONE' and agent_id.startswith(SOLO_AGENT_PREFIX):
            raise ValueError('A standalone model profile cannot run in a Chat room')
        agent = await self.store.get_agent(agent_id)
        if agent is None or agent['owner_id'] != owner_id:
            raise LookupError('Unknown Harness agent')
        if not agent['enabled']:
            raise PermissionError('This Harness agent is disabled')
        provider = await self.store.get_provider(agent['provider_id'])
        if provider is None:
            raise LookupError('The agent\'s provider is not configured')
        problems = providers.validate_provider(provider)
        if problems:
            raise ValueError('; '.join(problems))
        if not prompt.strip():
            raise ValueError('A run needs a prompt')
        workspace = Path(agent['workspace_path']).resolve()
        if not workspace.is_dir():
            raise ValueError('The agent\'s workspace folder does not exist')

        key = self._host_key(owner_id, agent_id, scope, room_id)
        async with self._admissions.setdefault(key, asyncio.Lock()):
            current = self._hosts.get(key)
            if current is not None and self._run_key(current, current.engine_session_id) in self._runs:
                raise ValueError('This agent already has an active run in this scope')
            host = await self._host_for(owner_id, agent, scope, room_id, resume, session_id)
            session_id = await self.store.bind_session(
                owner_id, agent['id'], scope, room_id, host.engine_session_id, provider.route,
                agent['model_id'], workspace.as_posix(), now_ms())
            run_id = await self.store.create_run(
                owner_id, agent['id'], session_id, QUEUED, trace_id or uuid.uuid4().hex, now_ms(),
                room_id=room_id, parent_message_id=parent_message_id, caller_id=caller_id,
                prompt_text=prompt)
            self._runs[self._run_key(host, host.engine_session_id)] = run_id
            self._tasks[run_id] = asyncio.create_task(self._execute(host, run_id, prompt, agent))
            return run_id

    async def _execute(self, host: EngineHost, run_id: str, prompt: str,
                        agent: Dict[str, Any]) -> None:
        """Run one turn and record its outcome."""
        session_id = host.engine_session_id
        try:
            async with host.turn_lock:
                host.events.clear()
                await self.store.set_run_state(run_id, RUNNING, now_ms())
                blocks = [{'type': 'text', 'text': prompt}]
                if agent['instructions']:
                    blocks.insert(0, {'type': 'text', 'text': f"Agent instructions:\n{agent['instructions']}"})
                receipt = await host.connection.request('session/prompt', {
                    'sessionId': session_id,
                    'contentBlocks': blocks,
                })
                # The receipt is an enqueue acknowledgement, not a result.
                if not isinstance(receipt, dict) or not receipt.get('messageId'):
                    raise RuntimeError('The engine did not acknowledge the prompt')
                await host.connection.request('session/wait', {'sessionId': session_id})
            text, interrupted, failure = self._root_result(host, session_id)
            if failure:
                await self.store.set_run_state(run_id, FAILED, now_ms(),
                                              error={'message': failure})
            elif interrupted:
                await self.store.set_run_state(run_id, CANCELLED, now_ms())
            elif not text.strip():
                await self.store.set_run_state(run_id, FAILED, now_ms(), error={
                    'message': 'The engine settled the turn without committing an assistant message'})
            else:
                await self.store.set_run_state(run_id, COMPLETED, now_ms(), result_text=text)
        except asyncio.CancelledError:
            raise
        except Exception as error:
            await self.store.set_run_state(run_id, FAILED, now_ms(),
                                          error={'message': str(error)})
        finally:
            self._runs.pop(self._run_key(host, session_id), None)
            self._tasks.pop(run_id, None)

    @staticmethod
    def _root_result(host: EngineHost, session_id: str) -> Tuple[str, bool, str]:
        """Return the committed root assistant text, whether it was cut short,
        and the failure the engine reported.

        The committed assistant message carries its blocks under ``content``.
        A reasoning block is a separate block type and is not part of the
        answer the caller sees.

        An ``assistant/attempt`` settlement means the stream failed or was
        aborted; the turn then ends with an error rather than a message. Such
        a turn produced no answer and is reported as a failure, never as an
        empty success.
        """
        messages = host.root_messages(session_id)
        failure = host.turn_failure(session_id)
        if failure:
            return '', False, failure
        if not messages:
            return '', False, ''
        event = messages[-1]
        data = event.get('data') or {}
        message = data.get('message') or {}
        content = message.get('content')
        if isinstance(content, str):
            return content, bool(data.get('interrupted')), ''
        parts = []
        for block in content or []:
            if isinstance(block, dict) and block.get('type') == 'text':
                parts.append(block.get('text') or '')
        return ''.join(parts), bool(data.get('interrupted')), ''

    async def wait_for_run(self, run_id: str, timeout: Optional[float] = None) -> Optional[dict]:
        """Wait for a run to settle and return its record."""
        task = self._tasks.get(run_id)
        if task is not None:
            try:
                await asyncio.wait_for(asyncio.shield(task), timeout)
            except (asyncio.TimeoutError, asyncio.CancelledError):
                pass
            except Exception:
                pass
        return await self.store.get_run(run_id)

    # ── stop ───────────────────────────────────────────────────────────────

    async def stop_run(self, run_id: str) -> Optional[dict]:
        """Stop one run.

        The engine's public wire has no per-prompt cancel, so the run's engine
        instance is stopped. Termination is confirmed from the process exit
        before the run is reported as cancelled; an instance that does not
        exit leaves the run in the recovery state.
        """
        run = await self.store.get_run(run_id)
        if run is None:
            return None
        scope = 'ROOM' if run['room_id'] else 'STANDALONE'
        key = self._host_key(run['owner_id'], run['agent_id'], scope, run['room_id'])
        async with self._admissions.setdefault(key, asyncio.Lock()):
            run = await self.store.get_run(run_id)
            if run is None or run['state'] not in ACTIVE_STATES:
                return run
            host = self._hosts.get(key)
            if host is not None and self._runs.get(self._run_key(host, host.engine_session_id)) == run_id:
                await self._stop_work(host)
            else:
                await self.store.set_run_state(run_id, RECOVERY_REQUIRED, now_ms(),
                                              error={'message': 'The owning engine is unavailable'})
            return await self.store.get_run(run_id)

    async def _stop_work(self, host: EngineHost) -> bool:
        run_key = self._run_key(host, host.engine_session_id)
        run_id = self._runs.pop(run_key, None)
        task = self._tasks.pop(run_id, None) if run_id else None
        if task is not None and not task.done():
            task.cancel()
            try:
                await task
            except asyncio.CancelledError:
                pass
        confirmed = await self._stop_host(host) is not None
        if run_id is not None:
            if confirmed:
                await self.store.set_run_state(run_id, CANCELLED, now_ms())
            else:
                await self.store.set_run_state(run_id, RECOVERY_REQUIRED, now_ms(),
                                              error={'message': 'The engine did not confirm termination'})
        return confirmed

    async def stop_room(self, room_id: str) -> int:
        """Stop the engine work of one room. Returns the number of hosts stopped."""
        stopped = 0
        for key in list(self._admissions):
            async with self._admissions[key]:
                host = self._hosts.get(key)
                if host is not None and host.room_id == room_id:
                    stopped += int(await self._stop_work(host))
        return stopped

    async def stop_all(self, owner_id: Optional[str] = None) -> int:
        """Stop Suwon-si-managed engine work. Returns the number of hosts stopped."""
        stopped = 0
        for key in list(self._admissions):
            async with self._admissions[key]:
                host = self._hosts.get(key)
                if host is not None and (owner_id is None or host.owner_id == owner_id):
                    stopped += int(await self._stop_work(host))
        return stopped
