"""Storage for Suwon-si Harness agents, providers, sessions and runs.

Every statement is parameterized. Nothing here stores a secret: a provider row
carries the *name* of a credential reference, and the secret itself lives in
the OS credential store.
"""

from __future__ import annotations

import json
import uuid
from typing import Any, Dict, List, Optional

from . import providers
from .providers import ProviderRoute, route_key

#: Run states.
QUEUED = 'QUEUED'
RUNNING = 'RUNNING'
AWAITING_APPROVAL = 'AWAITING_APPROVAL'
COMPLETED = 'COMPLETED'
FAILED = 'FAILED'
CANCELLED = 'CANCELLED'
RECOVERY_REQUIRED = 'RECOVERY_REQUIRED'

ACTIVE_STATES = (QUEUED, RUNNING, AWAITING_APPROVAL)
SOLO_AGENT_PREFIX = 'solo-'


def new_id() -> str:
    """Return a fresh identifier for a record."""
    return uuid.uuid4().hex


def _row_to_route(row: Dict[str, Any]) -> ProviderRoute:
    return ProviderRoute(
        provider_id=row['id'],
        display_name=row['display_name'],
        api=row['api'],
        base_url=row['base_url'],
        models=list(json.loads(row['models_json'] or '[]')),
        credential_ref=row['credential_ref'],
        compat=dict(json.loads(row['compat_json'] or '{}')),
        route=row['route_key'],
    )


def _row_to_agent(row: Dict[str, Any]) -> Dict[str, Any]:
    row = dict(row)
    row['skills'] = list(json.loads(row.pop('skills_json') or '[]'))
    row['tool_allowlist'] = list(json.loads(row.pop('tool_allowlist_json') or '[]'))
    row['enabled'] = bool(row['is_enabled'])
    row.pop('is_enabled', None)
    return row


def _row_to_session(row: Dict[str, Any]) -> Dict[str, Any]:
    return dict(row)


def _row_to_run(row: Dict[str, Any]) -> Dict[str, Any]:
    row = dict(row)
    if row.get('error_json'):
        try:
            row['error'] = json.loads(row['error_json'])
        except json.JSONDecodeError:
            row['error'] = {'message': row['error_json']}
    row.pop('error_json', None)
    return row


class EngineStore:
    """Reads and writes the engine's own records."""

    def __init__(self, db):
        self.db = db

    # ── providers ──────────────────────────────────────────────────────────

    async def create_provider(self, owner_id: str, route: ProviderRoute, now_ms: int,
                              template_key: Optional[str] = None) -> str:
        provider_id = new_id()
        engine_route = route.route or providers.provider_route(
            template_key or route.provider_id, provider_id)
        await self.db.execute_write(
            '''INSERT INTO harness_providers
               (id, owner_id, route_key, display_name, api, base_url, models_json,
                credential_ref, compat_json, is_enabled, created_at_ms, updated_at_ms)
               VALUES (?,?,?,?,?,?,?,?,?,1,?,?)''',
            (provider_id, owner_id, engine_route, route.display_name, route.api,
             route.base_url, json.dumps(route.model_ids()), route.credential_ref,
             json.dumps(route.compat), now_ms, now_ms))
        return provider_id

    async def update_provider(self, provider_id: str, route: ProviderRoute, now_ms: int) -> None:
        await self.db.execute_write(
            '''UPDATE harness_providers SET display_name=?, api=?, base_url=?, models_json=?,
               credential_ref=?, compat_json=?, route_key=?, updated_at_ms=? WHERE id=?''',
            (route.display_name, route.api, route.base_url, json.dumps(route.model_ids()),
             route.credential_ref, json.dumps(route.compat), route.route or route_key(route.provider_id),
             now_ms, provider_id))

    async def delete_provider(self, provider_id: str) -> None:
        await self.db.execute_write('DELETE FROM harness_providers WHERE id=?', (provider_id,))

    async def list_providers(self, owner_id: str) -> List[Dict[str, Any]]:
        rows = await self.db.fetch_all(
            'SELECT * FROM harness_providers WHERE owner_id=? ORDER BY display_name', (owner_id,))
        return [_row_to_route(row) for row in rows]

    async def get_provider(self, provider_id: str) -> Optional[ProviderRoute]:
        row = await self.db.fetch_one('SELECT * FROM harness_providers WHERE id=?', (provider_id,))
        return _row_to_route(row) if row else None

    # ── agents ─────────────────────────────────────────────────────────────

    async def resolve_solo_agent(self, owner_id: str, provider_id: str, model_id: str,
                                 workspace_path: str, now_ms: int) -> str:
        """Reuse the private session binding for one owner, workspace and model."""
        route = json.dumps([owner_id, provider_id, model_id, workspace_path])
        agent_id = SOLO_AGENT_PREFIX + uuid.uuid5(uuid.NAMESPACE_URL, route).hex

        async def resolve(conn):
            async with conn.execute(
                '''SELECT models_json FROM harness_providers
                   WHERE id=? AND owner_id=? AND is_enabled=1''',
                (provider_id, owner_id),
            ) as cursor:
                row = await cursor.fetchone()
            if row is None or model_id not in json.loads(row[0]):
                raise ValueError('Select a model configured on one of your Harness providers')
            await conn.execute(
                '''INSERT INTO harness_agents
                   (id, owner_id, display_name, provider_id, model_id, workspace_path,
                    created_at_ms, updated_at_ms)
                   VALUES (?,?,?,?,?,?,?,?)
                   ON CONFLICT(id) DO NOTHING''',
                (agent_id, owner_id, agent_id, provider_id, model_id, workspace_path, now_ms, now_ms),
            )
            return agent_id

        return await self.db.execute_write(resolve)

    async def create_agent(self, owner_id: str, values: Dict[str, Any], now_ms: int) -> str:
        agent_id = new_id()
        await self.db.execute_write(
            '''INSERT INTO harness_agents
               (id, owner_id, display_name, provider_id, model_id, workspace_path, instructions,
                skills_json, tool_allowlist_json, approval_policy, is_enabled, created_at_ms,
                updated_at_ms)
               VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)''',
            (agent_id, owner_id, values['display_name'], values['provider_id'], values['model_id'],
             values['workspace_path'], values.get('instructions', ''),
             json.dumps(values.get('skills', [])), json.dumps(values.get('tool_allowlist', [])),
             values.get('approval_policy', 'ask'), 1 if values.get('enabled', True) else 0,
             now_ms, now_ms))
        return agent_id

    async def update_agent(self, agent_id: str, values: Dict[str, Any], now_ms: int) -> None:
        await self.db.execute_write(
            '''UPDATE harness_agents SET display_name=?, provider_id=?, model_id=?, workspace_path=?,
               instructions=?, skills_json=?, tool_allowlist_json=?, approval_policy=?, is_enabled=?,
               updated_at_ms=? WHERE id=?''',
            (values['display_name'], values['provider_id'], values['model_id'],
             values['workspace_path'], values.get('instructions', ''),
             json.dumps(values.get('skills', [])), json.dumps(values.get('tool_allowlist', [])),
             values.get('approval_policy', 'ask'), 1 if values.get('enabled', True) else 0,
             now_ms, agent_id))

    async def list_agents(self, owner_id: str) -> List[Dict[str, Any]]:
        rows = await self.db.fetch_all(
            'SELECT * FROM harness_agents WHERE owner_id=? ORDER BY display_name', (owner_id,))
        return [_row_to_agent(row) for row in rows]

    async def get_agent(self, agent_id: str) -> Optional[Dict[str, Any]]:
        row = await self.db.fetch_one('SELECT * FROM harness_agents WHERE id=?', (agent_id,))
        return _row_to_agent(row) if row else None

    # ── sessions ───────────────────────────────────────────────────────────

    async def bind_session(self, owner_id: str, agent_id: str, scope: str, room_id: Optional[str],
                           engine_session_id: str, provider_route: str, model_id: str,
                           workspace_path: str, now_ms: int) -> str:
        """Bind an engine session without removing runs attached to earlier sessions."""
        session_id = new_id()

        async def bind(conn):
            async with conn.execute(
                '''INSERT INTO harness_sessions
                   (id, owner_id, agent_id, scope, room_id, engine_session_id, provider_route,
                    model_id, workspace_path, created_at_ms, updated_at_ms)
                   VALUES (?,?,?,?,?,?,?,?,?,?,?)
                   ON CONFLICT (owner_id, agent_id, scope, IFNULL(room_id,''), engine_session_id)
                   DO UPDATE SET updated_at_ms=excluded.updated_at_ms
                   RETURNING id''',
                (session_id, owner_id, agent_id, scope, room_id, engine_session_id, provider_route,
                 model_id, workspace_path, now_ms, now_ms),
            ) as cursor:
                return (await cursor.fetchone())[0]

        return await self.db.execute_write(bind)

    async def get_session_for_scope(self, owner_id: str, agent_id: str, scope: str,
                                    room_id: Optional[str]) -> Optional[Dict[str, Any]]:
        row = await self.db.fetch_one(
            '''SELECT * FROM harness_sessions
               WHERE owner_id=? AND agent_id=? AND scope=? AND IFNULL(room_id,'')=IFNULL(?,'')
               ORDER BY created_at_ms DESC, rowid DESC LIMIT 1''',
            (owner_id, agent_id, scope, room_id))
        return _row_to_session(row) if row else None

    async def get_session(self, session_id: str) -> Optional[Dict[str, Any]]:
        row = await self.db.fetch_one('SELECT * FROM harness_sessions WHERE id=?', (session_id,))
        return _row_to_session(row) if row else None

    # ── runs ───────────────────────────────────────────────────────────────

    async def create_run(self, owner_id: str, agent_id: str, session_id: str, state: str,
                         trace_id: str, now_ms: int, room_id: Optional[str] = None,
                         parent_message_id: Optional[str] = None,
                         caller_id: Optional[str] = None,
                         prompt_text: str = '') -> str:
        run_id = new_id()
        await self.db.execute_write(
            '''INSERT INTO harness_runs
               (id, owner_id, agent_id, session_id, room_id, parent_message_id, caller_id, state,
                prompt_text, result_text, trace_id, created_at_ms, updated_at_ms)
               VALUES (?,?,?,?,?,?,?,?,?,'',?,?,?)''',
            (run_id, owner_id, agent_id, session_id, room_id, parent_message_id, caller_id,
             state, prompt_text, trace_id, now_ms, now_ms))
        return run_id

    async def set_run_state(self, run_id: str, state: str, now_ms: int,
                            result_text: Optional[str] = None,
                            error: Optional[Dict[str, Any]] = None) -> None:
        finished = now_ms if state in (COMPLETED, FAILED, CANCELLED, RECOVERY_REQUIRED) else None
        if error is not None:
            await self.db.execute_write(
                '''UPDATE harness_runs SET state=?, error_json=?, result_text=COALESCE(?, result_text),
                   finished_at_ms=COALESCE(?, finished_at_ms), updated_at_ms=? WHERE id=?''',
                (state, json.dumps(error), result_text, finished, now_ms, run_id))
            return
        await self.db.execute_write(
            '''UPDATE harness_runs SET state=?, result_text=COALESCE(?, result_text),
               finished_at_ms=COALESCE(?, finished_at_ms), updated_at_ms=? WHERE id=?''',
            (state, result_text, finished, now_ms, run_id))

    async def get_run(self, run_id: str) -> Optional[Dict[str, Any]]:
        row = await self.db.fetch_one('SELECT * FROM harness_runs WHERE id=?', (run_id,))
        return _row_to_run(row) if row else None

    async def list_runs(self, owner_id: str, agent_id: Optional[str] = None,
                        room_id: Optional[str] = None,
                        limit: int = 50) -> List[Dict[str, Any]]:
        clauses = ['owner_id=?']
        params: List[Any] = [owner_id]
        if agent_id:
            clauses.append('agent_id=?')
            params.append(agent_id)
        if room_id:
            clauses.append('room_id=?')
            params.append(room_id)
        params.append(limit)
        rows = await self.db.fetch_all(
            f'''SELECT * FROM harness_runs WHERE {' AND '.join(clauses)}
                ORDER BY created_at_ms DESC LIMIT ?''', tuple(params))
        return [_row_to_run(row) for row in rows]

    async def list_active_runs(self) -> List[Dict[str, Any]]:
        rows = await self.db.fetch_all(
            f'''SELECT * FROM harness_runs WHERE state IN ({','.join('?' * len(ACTIVE_STATES))})''',
            ACTIVE_STATES)
        return [_row_to_run(row) for row in rows]
