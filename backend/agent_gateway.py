"""Room-scoped execution ownership over the existing collaboration deliveries."""
import asyncio
import logging
import re
import secrets
import sqlite3
import time
import uuid

from collaboration import claim_delivery, digest, member, now_ms, one, passive_teammate


LOG = logging.getLogger(__name__)
ACTIVE = ('claimed', 'activating', 'running', 'generating', 'awaiting_approval', 'cancelling')
RUNNING = ACTIVE[1:-1]
RUNTIMES = ('connecting', 'listening', 'unavailable', 'unsupported', 'unauthenticated', 'disconnected')
FAILURES = ('provider_unavailable', 'attach_failed', 'turn_failed', 'output_limit',
            'timeout', 'cancelled', 'interrupted', 'protocol_error', 'permission_denied',
            'authentication_required')

_AUTH = """
SELECT s.room_id,s.participant_id,c.provider,c.mode,c.workspace,c.conversation_id,
       COALESCE(l.start_after_room_seq,0) AS start_after_room_seq
FROM collaboration_bridge_sessions s JOIN agent_conversations c USING(room_id,participant_id)
JOIN room_participants rp USING(room_id,participant_id)
JOIN participants p ON p.id=s.participant_id JOIN rooms r ON r.id=s.room_id
LEFT JOIN local_agent_launches l ON l.room_id=s.room_id AND l.participant_id=s.participant_id
WHERE s.token_hash=? AND s.revoked=0 AND s.expires_at_ms>? AND r.is_archived=0
  AND p.is_active=1 AND p.principal_type='EXTERNAL_AGENT' AND p.provider_kind='MCP'
  AND rp.room_role!='OBSERVER' AND rp.can_invoke_tools=0
  AND EXISTS(SELECT 1 FROM collaboration_credentials cc WHERE cc.participant_id=s.participant_id
      AND cc.revoked=0 AND cc.expires_at_ms>?)
"""

_EXECUTION = """
SELECT e.id,e.state,e.message_id,e.participant_id,d.state AS delivery_state,
       d.lease_until_ms,d.lease_token,d.response_id
FROM agent_executions e JOIN collaboration_deliveries d
  ON d.message_id=e.message_id AND d.recipient_id=e.participant_id
JOIN messages m ON m.id=e.message_id
WHERE e.id=? AND e.participant_id=? AND m.room_id=?
"""


def text_value(value, limit):
    if not isinstance(value, str) or not 1 <= len(value) <= limit or any(ord(c) < 32 for c in value):
        raise ValueError('Invalid execution configuration')
    return value


async def require_safe_backlog(conn, room, pid, through):
    if await one(conn, '''SELECT 1 FROM collaboration_deliveries d JOIN messages m ON m.id=d.message_id
        WHERE m.room_id=? AND d.recipient_id=? AND m.room_seq<=? AND (d.state='claimed' OR
          (d.state='pending' AND EXISTS(SELECT 1 FROM messages reply
            WHERE reply.parent_message_id=d.message_id AND reply.sender_id=d.recipient_id)))''',
        (room, pid, through)):
        raise ValueError('Resolve already claimed or answered deliveries before running older queued tags')


async def direct_launch_source(conn, owner, room, mid):
    stamp = now_ms()
    return await one(conn, '''SELECT p.id AS participant_id,c.provider,m.room_seq
        FROM messages m JOIN rooms r ON r.id=m.room_id
        JOIN collaboration_deliveries d ON d.message_id=m.id
        JOIN participants p ON p.id=d.recipient_id
        JOIN room_participants target ON target.room_id=r.id AND target.participant_id=p.id
        JOIN room_participants operator ON operator.room_id=r.id AND operator.participant_id=m.sender_id
        JOIN local_agent_launches l ON l.participant_id=p.id AND l.room_id!=r.id
        JOIN rooms source ON source.id=l.room_id
        JOIN room_participants source_owner ON source_owner.room_id=l.room_id AND source_owner.participant_id=m.sender_id
        JOIN room_participants source_target ON source_target.room_id=l.room_id AND source_target.participant_id=p.id
        JOIN collaboration_bridge_sessions s ON s.room_id=l.room_id AND s.participant_id=p.id
        JOIN agent_conversations c ON c.room_id=l.room_id AND c.participant_id=p.id
        WHERE m.id=? AND m.room_id=? AND m.sender_id=? AND m.sender_type='HUMAN' AND m.status='COMPLETED'
          AND r.room_kind='DIRECT' AND r.is_archived=0 AND r.title='DM: '||p.display_name
          AND p.is_active=1 AND p.principal_type='EXTERNAL_AGENT' AND p.provider_kind='MCP'
          AND target.room_role='MEMBER' AND operator.room_role='OWNER'
          AND source.is_archived=0 AND source.room_kind!='DIRECT'
          AND source_owner.room_role IN ('OWNER','MODERATOR')
          AND source_target.room_role!='OBSERVER' AND source_target.can_invoke_tools=0
          AND s.revoked=0 AND s.expires_at_ms>? AND c.mode='managed'
          AND EXISTS (SELECT 1 FROM collaboration_credentials cc WHERE cc.participant_id=p.id
                      AND cc.revoked=0 AND cc.expires_at_ms>?)
          AND d.state='pending'
          AND NOT EXISTS (SELECT 1 FROM messages reply WHERE reply.parent_message_id=m.id AND reply.sender_id=p.id)
        ORDER BY l.room_id LIMIT 1''', (mid, room, owner, stamp, stamp))


class AgentGateway:
    def __init__(self, chat):
        self.chat = chat
        self.changed = asyncio.Event()
        self.previews = {}

    def notify(self):
        previous, self.changed = self.changed, asyncio.Event()
        previous.set()

    async def _auth(self, token, conn=None):
        if not isinstance(token, str) or not re.fullmatch(r'[A-Za-z0-9_-]{43}', token):
            raise PermissionError('Bridge authentication required')
        stamp = now_ms()
        args = (digest(token), stamp, stamp)
        row = await one(conn, _AUTH, args) if conn else await self.chat.db.fetch_one(_AUTH, args)
        if not row:
            raise PermissionError('Bridge authentication required')
        return row

    async def enroll(self, owner, room, pid, provider, mode, workspace, conversation_id=None, *,
                     local=False, use_existing_teammate=False, include_pending=False, direct_message=None):
        if not re.fullmatch(r'[a-z][a-z0-9_]{0,31}', text_value(provider, 32)):
            raise ValueError('Invalid provider')
        if mode not in ('attached', 'managed') or (mode == 'attached') != (conversation_id is not None):
            raise ValueError('Attached mode requires an existing conversation; managed mode creates one')
        text_value(workspace, 4096)
        if conversation_id is not None:
            text_value(conversation_id, 256)
        token = secrets.token_urlsafe(32)

        async def transaction(conn):
            await member(conn, room, owner, admin=True)
            participant = await member(conn, room, pid, write=True)
            if participant['principal_type'] != 'EXTERNAL_AGENT':
                raise ValueError('Select an external agent without Common tool access')
            boundary = 0
            if direct_message is not None:
                source = await direct_launch_source(conn, owner, room, direct_message)
                if not local or not source or (source['participant_id'], source['provider']) != (pid, provider):
                    raise ValueError('The direct-message delivery is no longer eligible for automatic setup')
                # Older builds assigned tool access when opening a DM with a room teammate.
                if participant['can_invoke_tools']:
                    await conn.execute('UPDATE room_participants SET can_invoke_tools=0 WHERE room_id=? AND participant_id=?',
                                       (room, pid))
                boundary = source['room_seq'] - 1
            elif participant['can_invoke_tools']:
                raise ValueError('Select an external agent without Common tool access')
            if use_existing_teammate and direct_message is None:
                await passive_teammate(conn, room, pid)
            if local and direct_message is None:
                latest = (await one(conn, 'SELECT COALESCE(MAX(room_seq),0) AS seq FROM messages WHERE room_id=?',
                                    (room,)))['seq']
                if include_pending:
                    await require_safe_backlog(conn, room, pid, latest)
                else:
                    boundary = latest
            if local and await one(conn, '''SELECT 1 FROM local_agent_launches l
                JOIN agent_conversations c USING(room_id,participant_id)
                JOIN collaboration_bridge_sessions s USING(room_id,participant_id)
                JOIN collaboration_credentials cc ON cc.participant_id=l.participant_id
                WHERE l.room_id=? AND c.provider=? AND c.workspace=? AND s.revoked=0 AND cc.revoked=0 AND cc.expires_at_ms>?''',
                (room, provider, workspace, now_ms())):
                raise ValueError('This room already has an automatic teammate for this provider')
            await self._expire(conn, room)
            if await one(conn, """SELECT 1 FROM agent_executions e JOIN messages m ON m.id=e.message_id
                WHERE e.participant_id=? AND m.room_id=?
                AND e.state IN ('claimed','activating','running','generating','awaiting_approval','cancelling','ambiguous')""",
                (pid, room)):
                raise ValueError('Resolve the current execution before replacing its bridge')
            await conn.execute("""INSERT INTO collaboration_bridge_sessions
                (room_id,participant_id,token_hash,expires_at_ms) VALUES(?,?,?,?)
                ON CONFLICT(room_id,participant_id) DO UPDATE SET token_hash=excluded.token_hash,
                expires_at_ms=excluded.expires_at_ms,revoked=0,last_seen_at_ms=NULL,runtime_status='offline'""",
                (room, pid, digest(token), now_ms() + 30 * 86400000))
            await conn.execute("""INSERT INTO agent_conversations VALUES(?,?,?,?,?,?)
                ON CONFLICT(room_id,participant_id) DO UPDATE SET provider=excluded.provider,mode=excluded.mode,
                workspace=excluded.workspace,conversation_id=CASE
                    WHEN excluded.mode='managed' AND agent_conversations.mode='managed'
                      AND agent_conversations.provider=excluded.provider AND agent_conversations.workspace=excluded.workspace
                    THEN agent_conversations.conversation_id ELSE excluded.conversation_id END""",
                (room, pid, provider, mode, workspace, conversation_id))
            if local:
                await conn.execute('INSERT INTO local_agent_launches VALUES(?,?,?)', (room, pid, boundary))
            else:
                await conn.execute('DELETE FROM local_agent_launches WHERE room_id=? AND participant_id=?',
                                   (room, pid))
            return await self._auth(token, conn)

        try:
            config = await self.chat.db.execute_write(transaction)
        except sqlite3.IntegrityError:
            raise ValueError('Conversation is already associated with a bridge') from None
        self.notify()
        return dict(config, bridge_token=token)

    async def include_local_backlog(self, owner, room, pid):
        async def transaction(conn):
            await member(conn, room, owner, admin=True)
            launch = await one(conn, '''SELECT l.start_after_room_seq FROM local_agent_launches l
                JOIN collaboration_bridge_sessions s USING(room_id,participant_id)
                WHERE l.room_id=? AND l.participant_id=? AND s.revoked=0''', (room, pid))
            if launch is None:
                raise ValueError('No automatic worker is configured for this teammate')
            await require_safe_backlog(conn, room, pid, launch['start_after_room_seq'])
            await conn.execute('UPDATE local_agent_launches SET start_after_room_seq=0 WHERE room_id=? AND participant_id=?',
                               (room, pid))
        await self.chat.db.execute_write(transaction)
        self.notify()

    async def reconnect_local(self, room, pid):
        token = secrets.token_urlsafe(32)

        async def transaction(conn):
            if not await one(conn, '''SELECT 1 FROM local_agent_launches l
                JOIN collaboration_bridge_sessions s USING(room_id,participant_id)
                JOIN agent_conversations c USING(room_id,participant_id)
                WHERE l.room_id=? AND l.participant_id=? AND s.revoked=0 AND c.mode='managed' ''', (room, pid)):
                raise PermissionError('Local launch not authorized')
            await conn.execute('''UPDATE collaboration_bridge_sessions SET token_hash=?, expires_at_ms=?,
                last_seen_at_ms=NULL,runtime_status='offline' WHERE room_id=? AND participant_id=?''',
                (digest(token), now_ms() + 30 * 86400000, room, pid))
            return await self._auth(token, conn)

        config = await self.chat.db.execute_write(transaction)
        return dict(config, bridge_token=token)

    async def _expire(self, conn, room):
        stamp = now_ms()
        await conn.execute("""UPDATE agent_executions AS e SET
          state=CASE WHEN state='claimed' THEN 'failed' ELSE 'ambiguous' END,
          error_code='interrupted',updated_at_ms=?
          WHERE state IN ('claimed','activating','running','generating','awaiting_approval','cancelling')
          AND EXISTS (SELECT 1 FROM collaboration_deliveries d JOIN messages m ON m.id=d.message_id
              WHERE d.message_id=e.message_id AND d.recipient_id=e.participant_id
              AND m.room_id=? AND (d.state!='claimed' OR d.lease_until_ms<=?))""", (stamp, room, stamp))

    async def wait(self, token, status, timeout=20):
        if status not in RUNTIMES or type(timeout) is not int or not 0 <= timeout <= 25:
            raise ValueError('Invalid bridge wait options')

        async def heartbeat(conn):
            binding = await self._auth(token, conn)
            await self._expire(conn, binding['room_id'])
            await conn.execute("""UPDATE collaboration_bridge_sessions
                SET last_seen_at_ms=?,runtime_status=? WHERE room_id=? AND participant_id=?""",
                (now_ms(), status, binding['room_id'], binding['participant_id']))
        await self.chat.db.execute_write(heartbeat)
        deadline = time.monotonic() + timeout
        while True:
            signal = self.changed
            binding = await self._auth(token)
            if status == 'listening':
                pid = binding['participant_id']
                work = await self.chat.db.fetch_one("""SELECT d.message_id
                  FROM collaboration_deliveries d JOIN messages m ON m.id=d.message_id
                  WHERE d.recipient_id=? AND m.room_id=? AND m.status='COMPLETED'
                    AND m.room_seq>?
                    AND (d.state='pending' OR (d.state='claimed' AND d.lease_until_ms<=?))
                    AND NOT EXISTS (SELECT 1 FROM agent_executions e WHERE e.participant_id=d.recipient_id
                        AND e.state IN ('claimed','activating','running','generating','awaiting_approval','cancelling','ambiguous'))
                  ORDER BY m.room_seq LIMIT 1""", (pid, binding['room_id'], binding['start_after_room_seq'], now_ms()))
                if work:
                    return work
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                return {}
            try:
                await asyncio.wait_for(signal.wait(), remaining)
            except asyncio.TimeoutError:
                return {}

    async def claim(self, token, mid):
        lease, execution_id = secrets.token_urlsafe(32), uuid.uuid4().hex

        async def transaction(conn):
            binding = await self._auth(token, conn)
            pid, room = binding['participant_id'], binding['room_id']
            if not await one(conn, '''SELECT 1 FROM messages
                WHERE id=? AND room_id=? AND status='COMPLETED' AND room_seq>?''',
                (mid, room, binding['start_after_room_seq'])):
                raise ValueError('Delivery unavailable')
            await self._expire(conn, room)
            if await one(conn, """SELECT 1 FROM agent_executions WHERE participant_id=?
                AND state IN ('claimed','activating','running','generating','awaiting_approval','cancelling','ambiguous')""", (pid,)):
                raise ValueError('Delivery unavailable')
            await claim_delivery(conn, pid, mid, lease)
            await conn.execute("""INSERT INTO agent_executions
                (id,message_id,participant_id,requested_mode,state,updated_at_ms) VALUES(?,?,?,?,'claimed',?)
                ON CONFLICT(message_id,participant_id) DO UPDATE SET id=excluded.id,state='claimed',
                requested_mode=excluded.requested_mode,actual_mode=NULL,conversation_id=NULL,
                attempt=attempt+1,error_code=NULL,updated_at_ms=excluded.updated_at_ms""",
                (execution_id, mid, pid, binding['mode'], now_ms()))
            return binding

        binding = await self.chat.db.execute_write(transaction)
        LOG.info('bridge execution=%s state=claimed', execution_id)
        return dict(binding, execution_id=execution_id, lease=lease, lease_seconds=120, message_id=mid)

    async def _owned(self, conn, token, execution_id, lease):
        text_value(lease, 256)
        binding = await self._auth(token, conn)
        row = await one(conn, _EXECUTION, (execution_id, binding['participant_id'], binding['room_id']))
        if (not row or row['state'] not in ACTIVE or row['delivery_state'] != 'claimed'
                or row['lease_until_ms'] <= now_ms() or row['lease_token'] != digest(lease)):
            raise ValueError('Execution ownership expired or invalid')
        return binding, row

    async def context(self, token, execution_id, lease):
        async def transaction(conn):
            return await self._owned(conn, token, execution_id, lease)
        binding, row = await self.chat.db.execute_write(transaction)
        return await self.chat.context(binding['participant_id'], binding['room_id'], row['message_id'])

    async def renew(self, token, execution_id, lease):
        async def transaction(conn):
            binding, row = await self._owned(conn, token, execution_id, lease)
            stamp = now_ms()
            await conn.execute("""UPDATE collaboration_deliveries SET lease_until_ms=?
                WHERE message_id=? AND recipient_id=?""", (stamp + 120000, row['message_id'], binding['participant_id']))
            await conn.execute("""UPDATE collaboration_bridge_sessions SET last_seen_at_ms=?
                WHERE room_id=? AND participant_id=?""", (stamp, binding['room_id'], binding['participant_id']))
            return {'lease_seconds': 120, 'cancelling': row['state'] == 'cancelling'}
        return await self.chat.db.execute_write(transaction)

    async def progress(self, token, execution_id, lease, state, conversation_id=None, preview=None):
        if state not in ('activating', 'running', 'generating', 'awaiting_approval'):
            raise ValueError('Unknown execution event')
        if conversation_id is not None:
            text_value(conversation_id, 256)
        if preview is not None and (state != 'generating' or not isinstance(preview, str) or len(preview) > 1024):
            raise ValueError('Invalid execution preview')

        async def transaction(conn):
            binding, row = await self._owned(conn, token, execution_id, lease)
            if row['state'] == 'cancelling':
                return {'cancelling': True}
            if state == 'activating' and row['state'] not in ('claimed', 'activating'):
                raise ValueError('Execution already activated')
            if state != 'activating' and row['state'] not in RUNNING:
                raise ValueError('Activation must be recorded before runtime events')
            if conversation_id:
                if binding['conversation_id'] not in (None, conversation_id):
                    raise ValueError('Provider changed the mapped conversation')
                if binding['conversation_id'] is None:
                    await conn.execute('UPDATE agent_conversations SET conversation_id=? WHERE room_id=? AND participant_id=?',
                                       (conversation_id, binding['room_id'], binding['participant_id']))
            await conn.execute("""UPDATE agent_executions SET state=?,updated_at_ms=?,
                actual_mode=CASE WHEN ?='running' THEN requested_mode ELSE actual_mode END,
                conversation_id=COALESCE(?,conversation_id) WHERE id=?""",
                (state, now_ms(), state, conversation_id, execution_id))
            return {'cancelling': False}
        try:
            result = await self.chat.db.execute_write(transaction)
        except sqlite3.IntegrityError:
            raise ValueError('Conversation is already associated with a bridge') from None
        if not result['cancelling']:
            if preview is not None:
                self.previews.pop(execution_id, None)
                if len(self.previews) >= 256:
                    del self.previews[next(iter(self.previews))]
                self.previews[execution_id] = preview
            LOG.info('bridge execution=%s state=%s', execution_id, state)
        return result

    async def complete(self, token, execution_id, lease, text, recipients):
        binding = await self._auth(token)
        pid, room = binding['participant_id'], binding['room_id']
        execution = await self.chat.db.fetch_one(_EXECUTION, (execution_id, pid, room))
        if not execution:
            raise ValueError('Execution not found')

        async def finalize(conn, response_id):
            await self._auth(token, conn)
            row = await one(conn, _EXECUTION, (execution_id, pid, room))
            if row and row['state'] == 'completed' and row['response_id'] == response_id:
                return
            _, row = await self._owned(conn, token, execution_id, lease)
            if row['state'] not in RUNNING[1:]:
                raise ValueError('Provider has no confirmed turn or cancellation is pending')
            await conn.execute("""UPDATE collaboration_deliveries
                SET state='completed',response_id=?,lease_token=NULL,lease_until_ms=0
                WHERE message_id=? AND recipient_id=?""", (response_id, row['message_id'], pid))
            await conn.execute("UPDATE agent_executions SET state='completed',updated_at_ms=? WHERE id=?",
                               (now_ms(), execution_id))

        result = await self.chat.send(pid, room, text, recipients, 'bridge:' + execution_id,
                                      execution['message_id'], finalize=finalize)
        self.previews.pop(execution_id, None)
        LOG.info('bridge execution=%s state=completed', execution_id)
        return result

    async def fail(self, token, execution_id, lease, code, ambiguous=False):
        if code not in FAILURES or type(ambiguous) is not bool:
            raise ValueError('Unknown execution failure')

        async def transaction(conn):
            binding, row = await self._owned(conn, token, execution_id, lease)
            state = 'ambiguous' if ambiguous else 'cancelled' if code == 'cancelled' else 'failed'
            if not ambiguous:
                await conn.execute("""UPDATE collaboration_deliveries SET state='cancelled',lease_token=NULL
                    WHERE message_id=? AND recipient_id=?""", (row['message_id'], binding['participant_id']))
            await conn.execute('UPDATE agent_executions SET state=?,error_code=?,updated_at_ms=? WHERE id=?',
                               (state, code, now_ms(), execution_id))
            return {'state': state}
        result = await self.chat.db.execute_write(transaction)
        self.previews.pop(execution_id, None)
        self.notify()
        LOG.info('bridge execution=%s state=%s code=%s', execution_id, result['state'], code)
        return result

    async def member_removed(self, conn, room, pid):
        await conn.execute('DELETE FROM local_agent_launches WHERE room_id=? AND participant_id=?', (room, pid))
        await conn.execute('UPDATE collaboration_bridge_sessions SET revoked=1 WHERE room_id=? AND participant_id=?',
                           (room, pid))
        await conn.execute("""UPDATE agent_executions SET
          state=CASE WHEN state='claimed' THEN 'cancelled' ELSE 'ambiguous' END,
          error_code='interrupted',updated_at_ms=?
          WHERE participant_id=? AND message_id IN (SELECT id FROM messages WHERE room_id=?)
          AND state NOT IN ('cancelled','failed','completed')""", (now_ms(), pid, room))

    async def status(self, owner, room):
        async def transaction(conn):
            await member(conn, room, owner, admin=True)
            await self._expire(conn, room)
        await self.chat.db.execute_write(transaction)
        runtimes = await self.chat.db.fetch_all("""SELECT s.participant_id,p.display_name,p.handle,c.provider,c.mode,c.workspace,
          l.participant_id IS NOT NULL AS local_launch,
          c.conversation_id,s.last_seen_at_ms,CASE WHEN s.expires_at_ms>? AND s.last_seen_at_ms>=?
            THEN s.runtime_status ELSE 'offline' END AS status,
          (SELECT COUNT(*) FROM collaboration_deliveries d JOIN messages m ON m.id=d.message_id
            WHERE d.recipient_id=s.participant_id AND m.room_id=s.room_id AND d.state='pending'
              AND m.room_seq>COALESCE(l.start_after_room_seq,0)) AS queued,
          (SELECT COUNT(*) FROM collaboration_deliveries d JOIN messages m ON m.id=d.message_id
            WHERE d.recipient_id=s.participant_id AND m.room_id=s.room_id AND d.state='pending'
              AND m.room_seq<=l.start_after_room_seq) AS older_queued
          FROM collaboration_bridge_sessions s JOIN agent_conversations c USING(room_id,participant_id)
          JOIN participants p ON p.id=s.participant_id
          LEFT JOIN local_agent_launches l ON l.room_id=s.room_id AND l.participant_id=s.participant_id
          WHERE s.room_id=? AND s.revoked=0 ORDER BY p.display_name LIMIT 100""", (now_ms(), now_ms() - 60000, room))
        executions = await self.chat.db.fetch_all("""SELECT e.id,e.message_id,e.participant_id,e.state,e.error_code,e.attempt,
          e.requested_mode,e.actual_mode,e.conversation_id,d.response_id,e.updated_at_ms
          FROM agent_executions e JOIN messages m ON m.id=e.message_id
          JOIN collaboration_deliveries d ON d.message_id=e.message_id AND d.recipient_id=e.participant_id
          WHERE m.room_id=? ORDER BY e.updated_at_ms DESC LIMIT 100""", (room,))
        for execution in executions:
            if execution['state'] == 'generating' and execution['id'] in self.previews:
                execution['preview'] = self.previews[execution['id']]
        return {'runtimes': runtimes, 'executions': executions}

    async def cancel(self, owner, room, execution_id):
        async def transaction(conn):
            await member(conn, room, owner, admin=True)
            cur = await conn.execute("""UPDATE agent_executions SET state='cancelling',updated_at_ms=?
              WHERE id=? AND state IN ('claimed','activating','running','generating','awaiting_approval')
                AND EXISTS (SELECT 1 FROM messages m WHERE m.id=message_id AND m.room_id=?)""",
                (now_ms(), execution_id, room))
            if cur.rowcount != 1:
                raise ValueError('Execution is not cancellable')
        await self.chat.db.execute_write(transaction)
        self.notify()
        return {'cancelling': True}

    async def stop_room(self, room):
        async def transaction(conn):
            await conn.execute("""UPDATE agent_executions SET state='cancelling',updated_at_ms=?
              WHERE state IN ('claimed','activating','running','generating','awaiting_approval')
                AND message_id IN (SELECT id FROM messages WHERE room_id=?)""", (now_ms(), room))
            await conn.execute("""UPDATE collaboration_deliveries SET state='cancelled',lease_token=NULL
              WHERE state IN ('pending','claimed') AND message_id IN (SELECT id FROM messages WHERE room_id=?)
                AND NOT EXISTS (SELECT 1 FROM agent_executions e
                  WHERE e.message_id=collaboration_deliveries.message_id
                    AND e.participant_id=collaboration_deliveries.recipient_id
                    AND e.state IN ('cancelling','ambiguous'))""", (room,))
        await self.chat.db.execute_write(transaction)
        self.notify()

    async def resolve(self, owner, room, execution_id, retry=False):
        if type(retry) is not bool:
            raise ValueError('Specify whether to retry this delivery')

        async def transaction(conn):
            await member(conn, room, owner, admin=True)
            row = await one(conn, """SELECT e.message_id,e.participant_id FROM agent_executions e
                JOIN messages m ON m.id=e.message_id
                WHERE e.id=? AND m.room_id=? AND e.state='ambiguous'""", (execution_id, room))
            if not row:
                raise ValueError('No ambiguous execution to resolve')
            if retry:
                await member(conn, room, row['participant_id'], write=True)
            await conn.execute("""UPDATE collaboration_deliveries SET state=?,lease_token=NULL,lease_until_ms=0
                WHERE message_id=? AND recipient_id=?""",
                ('pending' if retry else 'cancelled', row['message_id'], row['participant_id']))
            await conn.execute('UPDATE agent_executions SET state=?,updated_at_ms=? WHERE id=?',
                               ('failed' if retry else 'cancelled', now_ms(), execution_id))
        await self.chat.db.execute_write(transaction)
        self.previews.pop(execution_id, None)
        self.notify()
        return {'resolved': True}
