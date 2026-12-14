"""Room-scoped collaboration operations, sharing the existing serialized DB writer.

Credentials identify principals; callers cannot supply sender roles or identities.
Transport adapters must authenticate before invoking these methods.
"""
import asyncio
import hashlib
import json
import re
import secrets
import time
import uuid
from pathlib import Path

_CODE_RE = re.compile(r'```[\s\S]*?```|~~~[\s\S]*?~~~|`[^`\n]*`')
_HANDOFF_LINE_RE = re.compile(r'^\s*HANDOFF\s*:\s*(.+)$', re.I | re.M)
_TOKEN_RE = re.compile(r'@[A-Za-z0-9._-]+|member-[0-9a-f]{32}|[A-Za-z0-9_-]{3,}')
_MAX_READ_BYTES = 131072


# A legacy Launch room can retain the local owner's identity in its metadata
# while that same identity has only a MEMBER row. Never infer ownership from
# a display name or replace an existing administrator.
REPAIR_LAUNCH_ROOM_OWNER = '''
UPDATE room_participants
SET room_role = 'OWNER'
WHERE room_id = 'room-global-control'
  AND room_role = 'MEMBER'
  AND EXISTS (
    SELECT 1 FROM rooms r JOIN participants p ON p.id = room_participants.participant_id
    WHERE r.id = room_participants.room_id AND r.is_archived = 0
      AND json_extract(r.metadata_json, '$.owner_id') = p.id
      AND p.handle = '@user' AND p.principal_type = 'HUMAN'
      AND p.provider_kind = 'LOCAL' AND p.is_active = 1
      AND NOT EXISTS (SELECT 1 FROM collaboration_credentials c WHERE c.participant_id = p.id)
  )
  AND NOT EXISTS (
    SELECT 1 FROM room_participants admin
    WHERE admin.room_id = room_participants.room_id AND admin.room_role IN ('OWNER', 'MODERATOR')
  )
'''


def now_ms():
    return int(time.time() * 1000)


def digest(token):
    return hashlib.sha256(token.encode('utf-8')).hexdigest()


def _strip_code_and_quotes(text):
    cleaned = _CODE_RE.sub('', text)
    return '\n'.join(line for line in cleaned.splitlines() if not line.lstrip().startswith('>'))


def _mentioned(text, token):
    return bool(token and re.search(r'(?<![\w@])' + re.escape(token) + r'(?![\w-])', text, re.I))


def _slug_handle(name):
    slug = re.sub(r'[^a-z0-9_-]+', '-', name.strip().lower()).strip('-')
    return '@' + (slug[:32] or 'agent')


async def one(conn, sql, args=()):
    async with conn.execute(sql, args) as cur:
        row = await cur.fetchone()
        return dict(zip([c[0] for c in cur.description], row)) if row else None


async def member(conn, room, pid, write=False, admin=False):
    row = await one(conn, '''SELECT rp.*,p.principal_type,p.display_name,p.handle
      FROM room_participants rp JOIN participants p ON p.id=rp.participant_id
      JOIN rooms r ON r.id=rp.room_id WHERE rp.room_id=? AND rp.participant_id=?
      AND p.is_active=1 AND r.is_archived=0''', (room, pid))
    if not row or (write and row['room_role'] == 'OBSERVER') or (admin and
       (row['principal_type'] != 'HUMAN' or row['room_role'] not in ('OWNER', 'MODERATOR'))):
        raise PermissionError('Room access denied')
    return row


async def passive_teammate(conn, room, pid):
    await member(conn, room, pid, write=True)
    identity = await one(conn, '''SELECT p.id AS participant_id,p.handle,p.display_name
        FROM participants p JOIN room_participants rp ON rp.participant_id=p.id
        WHERE p.id=? AND rp.room_id=? AND p.principal_type='EXTERNAL_AGENT' AND p.provider_kind='MCP'
          AND rp.room_role='MEMBER' AND rp.can_invoke_tools=0
          AND NOT EXISTS(SELECT 1 FROM room_participants other WHERE other.participant_id=p.id AND other.room_id!=rp.room_id)
          AND NOT EXISTS(SELECT 1 FROM agent_conversations c WHERE c.participant_id=p.id)''', (pid, room))
    if identity is None:
        raise ValueError('Choose an existing MCP room teammate without a managed or attached bridge.')
    return identity


async def claim_delivery(conn, pid, mid, lease):
    stamp = now_ms()
    cur = await conn.execute('''UPDATE collaboration_deliveries SET state='claimed',lease_until_ms=?,lease_token=?
      WHERE message_id=? AND recipient_id=? AND (state='pending' OR (state='claimed' AND lease_until_ms<?))
      AND NOT EXISTS (SELECT 1 FROM agent_executions e WHERE e.message_id=collaboration_deliveries.message_id
        AND e.participant_id=collaboration_deliveries.recipient_id
        AND e.state NOT IN ('claimed','failed','cancelled','completed'))''',
      (stamp + 120000, digest(lease), mid, pid, stamp))
    if cur.rowcount != 1:
        raise ValueError('Delivery unavailable')


def _public_message(row):
    meta = json.loads(row.get('metadata_json') or '{}')
    return {
        'id': row['id'],
        'room_id': row['room_id'],
        'room_seq': row['room_seq'],
        'sender_id': row['sender_id'],
        'sender_type': row['sender_type'],
        'display_name': row.get('display_name') or row['sender_id'],
        'handle': row.get('handle') or '',
        'parent_message_id': row.get('parent_message_id'),
        'status': row.get('status') or 'COMPLETED',
        'content_text': row['content_text'],
        'handoff_depth': int(meta.get('handoff_depth', 0) or 0),
        'recipient_ids': list(meta.get('recipient_ids') or []),
        'created_at_ms': row['created_at_ms'],
    }


class Collaboration:
    def __init__(self, db, publish=None):
        from agent_gateway import AgentGateway
        self.db, self.publish = db, publish
        self.gateway = AgentGateway(self)
        self.on_direct_message = None
        self._last_seen = {}
        self._active_waiters = {}

    def observe(self, pid, waiter_delta=0):
        self._last_seen[pid] = now_ms()
        if waiter_delta:
            self._active_waiters[pid] = max(0, self._active_waiters.get(pid, 0) + waiter_delta)

    def _presence(self, pid):
        if self._active_waiters.get(pid, 0) > 0:
            return 'active_waiter', self._last_seen.get(pid)
        seen = self._last_seen.get(pid)
        if seen and now_ms() - seen <= 60000:
            return 'recently_seen', seen
        return ('recently_seen' if seen else 'not_observed'), seen

    async def start(self):
        await self._migrate(1001, 'collaboration_v1', 'collaboration_schema.sql')
        await self._migrate(1002, 'agent_bridge_v1', 'agent_bridge_schema.sql')
        await self._migrate(1003, 'local_agent_launch_v1', 'local_agent_launch_schema.sql')
        await self._migrate(1004, 'local_agent_queue_boundary_v1', 'local_agent_queue_boundary.sql')
        await self._migrate(1005, 'suwon_engine_v1', 'suwon_engine_schema.sql')
        await self._migrate(1006, 'suwon_engine_session_history_v1', 'suwon_engine_session_history.sql')
        await self.db.execute_write(REPAIR_LAUNCH_ROOM_OWNER)

    async def _migrate(self, version, name, filename):
        schema = await asyncio.to_thread(Path(__file__).with_name(filename).read_text)
        checksum = hashlib.sha256(schema.encode()).hexdigest()
        existing = await self.db.fetch_one('SELECT checksum_sha256 FROM schema_migrations WHERE name=?', (name,))
        if existing:
            if existing['checksum_sha256'] != checksum:
                raise RuntimeError('Collaboration migration checksum mismatch')
        else:
            # Online backup before the additive migration, on a dedicated connection.
            import aiosqlite
            label = {1001: 'collaboration', 1002: 'agent-bridge', 1003: 'local-agent-launch',
                     1004: 'local-agent-queue-boundary', 1005: 'suwon-engine',
                     1006: 'suwon-engine-session-history'}[version]
            backup = str(Path(self.db.db_path).with_name('chat-before-' + label + '-' + uuid.uuid4().hex + '.db'))
            async with aiosqlite.connect(self.db.db_path) as connection:
                await connection.execute('VACUUM INTO ?', (backup,))
            async def migrate(conn):
                applied = await one(conn, 'SELECT checksum_sha256 FROM schema_migrations WHERE name=?', (name,))
                if applied:
                    if applied['checksum_sha256'] != checksum:
                        raise RuntimeError('Collaboration migration checksum mismatch')
                    return
                for statement in schema.split(';'):
                    if statement.strip():
                        await conn.execute(statement)
                await conn.execute('INSERT INTO schema_migrations VALUES(?,?,?,?)',
                                   (version, name, checksum, now_ms()))
            await self.db.execute_write(migrate)

    async def authenticate(self, token):
        if not isinstance(token, str) or not 43 <= len(token) <= 256:
            raise PermissionError('Authentication required')
        row = await self.db.fetch_one('''SELECT c.participant_id FROM collaboration_credentials c
          JOIN participants p ON p.id=c.participant_id WHERE c.token_hash=? AND c.revoked=0
          AND c.expires_at_ms>? AND p.is_active=1''', (digest(token), now_ms()))
        if not row:
            raise PermissionError('Authentication required')
        self.observe(row['participant_id'])
        return row['participant_id']

    async def verify_active(self, pid, token=None):
        if token is not None:
            checked = await self.authenticate(token)
            if checked != pid:
                raise PermissionError('Authentication required')
            return
        row = await self.db.fetch_one('SELECT 1 FROM participants WHERE id=? AND is_active=1', (pid,))
        if not row:
            raise PermissionError('Authentication required')
        self.observe(pid)

    async def rooms(self, pid):
        self.observe(pid)
        return await self.db.fetch_all('''SELECT r.id,r.title,r.room_kind,rp.room_role,r.max_consecutive_agent_hops
          FROM rooms r JOIN room_participants rp ON rp.room_id=r.id
          JOIN participants p ON p.id=rp.participant_id
          WHERE rp.participant_id=? AND p.is_active=1 AND r.is_archived=0
          ORDER BY r.updated_at_ms DESC''', (pid,))

    async def members(self, pid, room):
        self.observe(pid)
        await self.db.require_member(room, pid)
        rows = await self.db.fetch_all('''SELECT p.id,p.display_name,p.handle,p.principal_type,
          p.provider_kind,COALESCE(p.model_identifier,'') AS model_identifier,rp.room_role,
          COALESCE(json_extract(p.config_json,'$.role_title'),'') AS description FROM participants p
          JOIN room_participants rp ON rp.participant_id=p.id WHERE rp.room_id=? AND p.is_active=1
          ORDER BY rp.joined_at_ms ASC''', (room,))
        enriched = []
        for r in rows:
            presence, seen = self._presence(r['id'])
            enriched.append(dict(r, presence=presence, last_seen_at_ms=seen))
        return enriched

    async def messages(self, pid, room, after=0, limit=50, before=None):
        self.observe(pid)
        await self.db.require_member(room, pid)
        if type(after) is not int or after < 0 or type(limit) is not int or not 1 <= limit <= 200:
            raise ValueError('Invalid cursor or limit')
        if before is not None and (type(before) is not int or before <= 0):
            raise ValueError('Invalid before cursor')
        if before is None:
            rows = await self.db.fetch_all('''SELECT m.id,m.room_id,m.room_seq,m.sender_id,m.sender_type,
              p.display_name,p.handle,m.parent_message_id,m.status,m.content_text,m.metadata_json,m.created_at_ms
              FROM messages m JOIN participants p ON p.id=m.sender_id
              WHERE m.room_id=? AND m.room_seq>? AND m.status!='STREAMING'
              ORDER BY m.room_seq ASC LIMIT ?''', (room, after, limit))
        else:
            rows = await self.db.fetch_all('''SELECT m.id,m.room_id,m.room_seq,m.sender_id,m.sender_type,
              p.display_name,p.handle,m.parent_message_id,m.status,m.content_text,m.metadata_json,m.created_at_ms
              FROM messages m JOIN participants p ON p.id=m.sender_id
              WHERE m.room_id=? AND m.room_seq>? AND m.room_seq<? AND m.status!='STREAMING'
              ORDER BY m.room_seq DESC LIMIT ?''', (room, after, before, limit))
            rows.reverse()
        selected, total_bytes = [], 0
        for r in rows:
            item = _public_message(r)
            size = len(item['content_text'].encode('utf-8'))
            if selected and total_bytes + size > _MAX_READ_BYTES:
                break
            selected.append(item)
            total_bytes += size
        return selected

    async def context(self, pid, room, message_id=None):
        roster = await self.members(pid, room)
        room_row = await self.db.fetch_one('SELECT id,title,max_consecutive_agent_hops FROM rooms WHERE id=? AND is_archived=0', (room,))
        if not room_row:
            raise PermissionError('Room access denied')
        stats = await self.db.fetch_one("SELECT COUNT(*) AS cnt, MIN(room_seq) AS min_seq, MAX(room_seq) AS max_seq FROM messages WHERE room_id=? AND status!='STREAMING'", (room,))
        total_messages = int((stats or {}).get('cnt') or 0)
        rows = await self.db.fetch_all('''SELECT m.id,m.room_id,m.room_seq,m.sender_id,m.sender_type,
          p.display_name,p.handle,m.parent_message_id,m.status,m.content_text,m.metadata_json,m.created_at_ms
          FROM messages m JOIN participants p ON p.id=m.sender_id
          WHERE m.room_id=? AND m.status!='STREAMING' ORDER BY m.room_seq DESC LIMIT 50''', (room,))
        # Never share private reasoning/metadata; bound the payload independently of message count.
        budget, selected, clipped = 64000, [], False
        for row in rows:
            item = _public_message(row)
            text = item['content_text']
            if len(text) > budget:
                text = text[:budget]
                clipped = True
            item['content_text'] = text
            selected.append(item)
            budget -= len(text)
            if budget <= 0:
                if len(selected) < len(rows):
                    clipped = True
                break
        selected.reverse()

        triggering = None
        parent_chain = []
        if message_id is not None:
            if not isinstance(message_id, str) or not message_id:
                raise ValueError('Invalid message_id')
            trig_row = await self.db.fetch_one('''SELECT m.id,m.room_id,m.room_seq,m.sender_id,m.sender_type,
              p.display_name,p.handle,m.parent_message_id,m.status,m.content_text,m.metadata_json,m.created_at_ms
              FROM messages m JOIN participants p ON p.id=m.sender_id
              WHERE m.id=? AND m.room_id=? AND m.status!='STREAMING' ''', (message_id, room))
            if not trig_row:
                raise ValueError('Unknown message in room')
            triggering = _public_message(trig_row)
            seen = {triggering['id']}
            cur_parent = triggering['parent_message_id']
            for _ in range(32):
                if not cur_parent or cur_parent in seen:
                    break
                seen.add(cur_parent)
                prow = await self.db.fetch_one('''SELECT m.id,m.room_id,m.room_seq,m.sender_id,m.sender_type,
                  p.display_name,p.handle,m.parent_message_id,m.status,m.content_text,m.metadata_json,m.created_at_ms
                  FROM messages m JOIN participants p ON p.id=m.sender_id
                  WHERE m.id=? AND m.room_id=? AND m.status!='STREAMING' ''', (cur_parent, room))
                if not prow:
                    break
                pitem = _public_message(prow)
                if len(pitem['content_text']) > 4000:
                    pitem['content_text'] = pitem['content_text'][:4000]
                    clipped = True
                parent_chain.append(pitem)
                cur_parent = pitem['parent_message_id']
            parent_chain.reverse()

        earliest = selected[0]['room_seq'] if selected else None
        latest = selected[-1]['room_seq'] if selected else None
        return {
            'room': room_row,
            'members': roster,
            'triggering_message': triggering,
            'parent_chain': parent_chain,
            'messages': selected,
            'history_is_bounded': True,
            'history_is_truncated': bool(clipped or len(selected) < total_messages),
            'total_messages': total_messages,
            'earliest_room_seq': earliest,
            'latest_room_seq': latest,
        }

    async def send(self, pid, room, text, recipients, nonce, parent=None, *, finalize=None):
        self.observe(pid)
        if not isinstance(text, str) or not text.strip() or len(text.encode('utf-8')) > 65536:
            raise ValueError('Message must contain 1–65536 bytes')
        if not isinstance(nonce, str) or not 1 <= len(nonce) <= 128:
            raise ValueError('An idempotency nonce is required')
        if not isinstance(recipients, list) or len(recipients) > 100 or any(not isinstance(r, str) or not r for r in recipients):
            raise ValueError('Invalid recipients')

        async def transaction(conn):
            sender = await member(conn, room, pid, write=True)
            old = await one(conn, 'SELECT message_id FROM message_nonces WHERE sender_id=? AND room_id=? AND nonce=?', (pid, room, nonce))
            if old:
                old_msg = await one(conn, 'SELECT room_seq,content_text,parent_message_id,metadata_json FROM messages WHERE id=?', (old['message_id'],))
                if old_msg and (old_msg['content_text'] != text or (old_msg['parent_message_id'] or None) != parent):
                    raise ValueError('Nonce already used for a different message')
                meta = json.loads((old_msg or {}).get('metadata_json') or '{}')
                if finalize:
                    await finalize(conn, old['message_id'])
                return {
                    'message_id': old['message_id'],
                    'room_seq': (old_msg or {}).get('room_seq', 0),
                    'handoff_depth': int(meta.get('handoff_depth', 0) or 0),
                    'recipient_ids': list(meta.get('recipient_ids') or []),
                    'duplicate': True,
                }
            prior = await one(conn, 'SELECT * FROM messages WHERE id=? AND room_id=?', (parent, room)) if parent else None
            if parent and not prior:
                raise ValueError('Reply must reference this room')
            if prior and not finalize and sender['principal_type'] == 'EXTERNAL_AGENT' and await one(conn, '''
                SELECT 1 FROM local_agent_launches l JOIN collaboration_deliveries d ON d.recipient_id=l.participant_id
                WHERE l.room_id=? AND l.participant_id=? AND d.message_id=? AND d.state!='cancelled'
                  AND ?>l.start_after_room_seq
            ''', (room, pid, parent, prior['room_seq'])):
                raise ValueError('Common’s automatic worker owns replies to this delivery')
            if sender['principal_type'] != 'HUMAN' and recipients and not prior:
                raise ValueError('Agent handoffs must reference the triggering message')
            hops = 0 if sender['principal_type'] == 'HUMAN' else (json.loads(prior['metadata_json']).get('handoff_depth', 0) + 1 if prior else 1)
            settings = await one(conn, 'SELECT max_consecutive_agent_hops FROM rooms WHERE id=?', (room,))
            if hops > settings['max_consecutive_agent_hops']:
                raise ValueError('Room handoff limit reached')
            async with conn.execute('''SELECT rp.participant_id,p.principal_type,rp.room_role
              FROM room_participants rp JOIN participants p ON p.id=rp.participant_id
              WHERE rp.room_id=? AND p.is_active=1''', (room,)) as cur:
                roster = await cur.fetchall()
            all_active = {r[0]: (r[1], r[2]) for r in roster}
            eligible_ais = {rid for rid, (pt, role) in all_active.items() if pt in ('PRIMARY_AI', 'EXTERNAL_AGENT') and role != 'OBSERVER'}
            if recipients == ['@everyone']:
                delivery_targets = eligible_ais - {pid}
                mentioned_ids = sorted(delivery_targets)
            else:
                if '@everyone' in recipients:
                    raise ValueError("Use ['@everyone'] alone to broadcast to all room AIs")
                requested = set(recipients)
                if pid in requested:
                    raise ValueError('Cannot deliver to self')
                if not requested <= set(all_active):
                    raise ValueError('Invalid room recipients')
                if any(all_active[r][1] == 'OBSERVER' for r in requested):
                    raise ValueError('Observers cannot receive delivery requests')
                delivery_targets = {r for r in requested if r in eligible_ais}
                mentioned_ids = sorted(requested)
            if sender['principal_type'] != 'HUMAN' and hops >= settings['max_consecutive_agent_hops'] and delivery_targets:
                raise ValueError('Room handoff limit reached; reply without AI recipients to conclude')
            mid, stamp = str(uuid.uuid4()), now_ms()
            seq = (await one(conn, 'SELECT COALESCE(MAX(room_seq),0)+1 AS n FROM messages WHERE room_id=?', (room,)))['n']
            metadata = json.dumps({
                'sender_display': sender['display_name'],
                'recipient_ids': mentioned_ids,
                'delivery_recipient_ids': sorted(delivery_targets),
                'handoff_depth': hops,
            })
            await conn.execute('''INSERT INTO messages(id,room_id,room_seq,sender_id,sender_type,parent_message_id,
              message_kind,status,content_text,metadata_json,trace_id,created_at_ms,updated_at_ms)
              VALUES(?,?,?,?,?,?,'TEXT','COMPLETED',?,?,?,?,?)''',
              (mid, room, seq, pid, sender['principal_type'], parent, text, metadata, mid, stamp, stamp))
            await conn.execute('INSERT INTO message_nonces VALUES(?,?,?,?)', (pid, room, nonce, mid))
            for target in sorted(delivery_targets):
                await conn.execute('INSERT INTO collaboration_deliveries(message_id,recipient_id) VALUES(?,?)', (mid, target))
            if finalize:
                await finalize(conn, mid)
            return {
                'message_id': mid,
                'room_seq': seq,
                'handoff_depth': hops,
                'recipient_ids': mentioned_ids,
                'duplicate': False,
            }
        result = await self.db.execute_write(transaction)
        self.gateway.notify()
        if self.publish and not result['duplicate']:
            await self.publish(result['message_id'])
        return result

    async def route_local_reply(self, owner, mid, lease=None):
        """Publish a completed provider reply already saved by the trusted desktop."""
        async def transaction(conn):
            row = await one(conn, '''SELECT m.*,p.provider_kind FROM messages m
              JOIN participants p ON p.id=m.sender_id WHERE m.id=?''', (mid,))
            if not row or row['status'] != 'COMPLETED' or row['sender_type'] not in ('PRIMARY_AI', 'EXTERNAL_AGENT'):
                raise ValueError('A completed local provider reply is required')
            await member(conn, row['room_id'], owner, admin=True)
            await member(conn, row['room_id'], row['sender_id'], write=True)
            if row['provider_kind'] in ('MCP', 'REMOTE'):
                raise PermissionError('External identities must use their own credential')
            old = await one(conn, 'SELECT message_id FROM message_nonces WHERE sender_id=? AND room_id=? AND nonce=?',
                          (row['sender_id'], row['room_id'], mid))
            if old:
                if lease is not None:
                    await conn.execute(
                        '''UPDATE collaboration_deliveries SET state='completed',lease_token=NULL
                           WHERE message_id=? AND recipient_id=? AND state='claimed' AND lease_token=?''',
                        (row['parent_message_id'], row['sender_id'], digest(lease)),
                    )
                meta_old = json.loads(row['metadata_json'] or '{}')
                return {
                    'message_id': mid,
                    'duplicate': True,
                    'recipient_ids': list(meta_old.get('recipient_ids') or []),
                    'handoff_depth': int(meta_old.get('handoff_depth', 0) or 0),
                    'handoff_limit_reached': bool(meta_old.get('handoff_limit_reached', False)),
                    'routing_error': meta_old.get('routing_error'),
                }
            parent = await one(conn, 'SELECT * FROM messages WHERE id=? AND room_id=?', (row['parent_message_id'], row['room_id']))
            if not parent:
                raise ValueError('Provider reply must retain its parent message')
            if lease is not None:
                delivery = await one(conn, '''SELECT 1 FROM collaboration_deliveries WHERE message_id=? AND recipient_id=?
                  AND state='claimed' AND lease_token=? AND lease_until_ms>?''',
                  (parent['id'], row['sender_id'], digest(lease), now_ms()))
                if not delivery:
                    raise ValueError('Delivery lease expired or invalid')
            hops = json.loads(parent['metadata_json']).get('handoff_depth', 0) + 1
            settings = await one(conn, 'SELECT max_consecutive_agent_hops FROM rooms WHERE id=?', (row['room_id'],))
            if hops > settings['max_consecutive_agent_hops']:
                raise ValueError('Room handoff limit reached')
            async with conn.execute('''SELECT p.id,p.handle,p.display_name,p.principal_type,rp.room_role
              FROM participants p JOIN room_participants rp ON rp.participant_id=p.id
              WHERE rp.room_id=? AND p.is_active=1''', (row['room_id'],)) as cur:
                roster = await cur.fetchall()

            # Code examples and quoted discussion must not accidentally delegate work.
            content = _strip_code_and_quotes(row['content_text'])
            everyone = _mentioned(content, '@everyone')
            eligible_ais = {r[0] for r in roster if r[3] in ('PRIMARY_AI', 'EXTERNAL_AGENT') and r[4] != 'OBSERVER'}
            handle_map = {}
            alias_map = {}
            all_ids = {r[0] for r in roster}
            for identity, handle, name, ptype, rrole in roster:
                if handle:
                    handle_map[handle.casefold()] = identity
                for alias in {'@' + name, '@' + ''.join(name.split())}:
                    alias_map.setdefault(alias.casefold(), set()).add(identity)

            targets = set()
            routing_errors = []
            if everyone:
                targets.update(eligible_ais - {row['sender_id']})

            # Parse explicit HANDOFF: lines first for unambiguous structured text handoffs.
            for m in _HANDOFF_LINE_RE.finditer(content):
                spec = m.group(1).strip()
                if spec.lower() in ('none', 'no', 'n/a', '-'):
                    continue
                for tok in _TOKEN_RE.findall(spec):
                    low = tok.casefold()
                    if low == '@everyone':
                        targets.update(eligible_ais - {row['sender_id']})
                    elif tok in all_ids:
                        if tok == row['sender_id']:
                            continue
                        if tok not in eligible_ais:
                            routing_errors.append(f'Target {tok} cannot execute deliveries')
                        else:
                            targets.add(tok)
                    elif low in handle_map:
                        tid = handle_map[low]
                        if tid != row['sender_id']:
                            if tid not in eligible_ais:
                                routing_errors.append(f'Target {tok} is not an eligible AI member')
                            else:
                                targets.add(tid)
                    elif low in alias_map:
                        ids = alias_map[low]
                        if len(ids) > 1:
                            routing_errors.append(f'Ambiguous recipient {tok}; use exact @handle')
                        else:
                            tid = next(iter(ids))
                            if tid != row['sender_id']:
                                if tid not in eligible_ais:
                                    routing_errors.append(f'Target {tok} is not an eligible AI member')
                                else:
                                    targets.add(tid)
                    elif tok.startswith('@'):
                        routing_errors.append(f'Unknown handoff recipient {tok}')

            # Match exact handles and unambiguous @display_name mentions in prose.
            for handle_cf, identity in handle_map.items():
                if _mentioned(content, handle_cf) and identity != row['sender_id'] and identity in eligible_ais:
                    targets.add(identity)
            for alias_cf, identities in alias_map.items():
                if not _mentioned(content, alias_cf):
                    continue
                if len(identities) == 1:
                    tid = next(iter(identities))
                    if tid != row['sender_id'] and tid in eligible_ais:
                        targets.add(tid)
                elif len(identities) > 1 and not (identities & targets):
                    routing_errors.append(f'Ambiguous mention {alias_cf} matches multiple room members; use exact @handle')

            targets.discard(row['sender_id'])
            limit_hit = False
            if hops >= settings['max_consecutive_agent_hops'] and targets:
                targets.clear()
                limit_hit = True

            # Avoid leaving slower concurrent desktop replies behind already-published room_seq cursors.
            ahead = await one(conn, "SELECT 1 FROM messages WHERE room_id=? AND room_seq>? AND status!='STREAMING'",
                              (row['room_id'], row['room_seq']))
            new_seq = row['room_seq']
            if ahead:
                new_seq = (await one(conn, 'SELECT COALESCE(MAX(room_seq),0)+1 AS n FROM messages WHERE room_id=?', (row['room_id'],)))['n']

            routing_error = '; '.join(dict.fromkeys(routing_errors)) if routing_errors else None
            meta = json.loads(row['metadata_json'] or '{}')
            meta.update(handoff_depth=hops, recipient_ids=sorted(targets), handoff_limit_reached=limit_hit)
            if routing_error:
                meta['routing_error'] = routing_error
            await conn.execute('UPDATE messages SET metadata_json=?, room_seq=? WHERE id=?', (json.dumps(meta), new_seq, mid))
            for target in sorted(targets):
                await conn.execute('INSERT OR IGNORE INTO collaboration_deliveries(message_id,recipient_id) VALUES(?,?)', (mid, target))
            await conn.execute('INSERT INTO message_nonces VALUES(?,?,?,?)', (row['sender_id'], row['room_id'], mid, mid))
            if lease is not None:
                await conn.execute("UPDATE collaboration_deliveries SET state='completed',response_id=?,lease_token=NULL WHERE message_id=? AND recipient_id=?",
                                   (mid, parent['id'], row['sender_id']))
            else:
                await conn.execute("UPDATE collaboration_deliveries SET state='completed',response_id=?,lease_token=NULL WHERE message_id=? AND recipient_id=? AND state='pending'",
                                   (mid, parent['id'], row['sender_id']))
            return {
                'message_id': mid,
                'duplicate': False,
                'recipient_ids': sorted(targets),
                'handoff_depth': hops,
                'handoff_limit_reached': limit_hit,
                'routing_error': routing_error,
            }
        result = await self.db.execute_write(transaction)
        self.gateway.notify()
        if self.publish and not result['duplicate']:
            await self.publish(mid)
        return result

    async def route_local_message(self, pid, room, mid, text, recipients):
        """Adopt an already-persisted desktop send without inserting a duplicate."""
        async def transaction(conn):
            await member(conn, room, pid, write=True)
            row = await one(conn, 'SELECT * FROM messages WHERE id=? AND room_id=? AND sender_id=? AND sender_type=\'HUMAN\'', (mid, room, pid))
            if not row or row['content_text'] != text:
                raise ValueError('Desktop message does not match authenticated sender')
            meta = json.loads(row['metadata_json'] or '{}')
            first_dispatch = not meta.get('desktop_dispatched')
            meta['desktop_dispatched'] = True
            meta.setdefault('handoff_depth', 0)
            valid_targets = []
            for target in dict.fromkeys(recipients):
                trow = await member(conn, room, target)
                if target == pid:
                    raise ValueError('Cannot deliver to self')
                if trow['principal_type'] in ('PRIMARY_AI', 'EXTERNAL_AGENT') and trow['room_role'] != 'OBSERVER':
                    valid_targets.append(target)
                    await conn.execute('INSERT OR IGNORE INTO collaboration_deliveries(message_id,recipient_id) VALUES(?,?)', (mid, target))
            meta['recipient_ids'] = valid_targets
            await conn.execute('UPDATE messages SET metadata_json=? WHERE id=?', (json.dumps(meta), mid))
            await conn.execute('INSERT OR IGNORE INTO message_nonces VALUES(?,?,?,?)', (pid, room, mid, mid))
            if valid_targets and first_dispatch and self.on_direct_message:
                return await one(conn, "SELECT 1 FROM rooms WHERE id=? AND room_kind='DIRECT'", (room,))
        direct = await self.db.execute_write(transaction)
        if direct:
            await self.on_direct_message(pid, room, mid)
        self.gateway.notify()
        if self.publish:
            await self.publish(mid)

    async def inbox(self, pid):
        self.observe(pid)
        return await self.db.fetch_all('''SELECT d.message_id,d.state,m.room_id,r.title AS room_title,m.room_seq,
          m.sender_id,m.sender_type,sender.display_name AS sender_display_name,m.parent_message_id,
          m.content_text,m.created_at_ms,COALESCE(json_extract(m.metadata_json,'$.handoff_depth'),0) AS handoff_depth,
          r.max_consecutive_agent_hops
          FROM collaboration_deliveries d
          JOIN messages m ON m.id=d.message_id
          JOIN rooms r ON r.id=m.room_id
          JOIN participants sender ON sender.id=m.sender_id
          JOIN participants p ON p.id=d.recipient_id
          JOIN room_participants rp ON rp.room_id=m.room_id AND rp.participant_id=d.recipient_id
          WHERE d.recipient_id=? AND r.is_archived=0 AND p.is_active=1 AND rp.room_role!='OBSERVER'
          AND NOT EXISTS (SELECT 1 FROM local_agent_launches l
            WHERE l.room_id=m.room_id AND l.participant_id=d.recipient_id AND m.room_seq>l.start_after_room_seq)
          AND (d.state='pending' OR (d.state='claimed' AND d.lease_until_ms<?))
          AND NOT EXISTS (SELECT 1 FROM agent_executions e WHERE e.message_id=d.message_id
            AND e.participant_id=d.recipient_id AND e.state NOT IN ('claimed','failed','cancelled','completed'))
          ORDER BY m.created_at_ms ASC LIMIT 100''', (pid, now_ms()))

    async def claim(self, pid, mid):
        self.observe(pid)
        lease = secrets.token_urlsafe(32)
        async def transaction(conn):
            msg = await one(conn, 'SELECT room_id,room_seq FROM messages WHERE id=?', (mid,))
            if not msg:
                raise ValueError('Unknown message')
            await member(conn, msg['room_id'], pid, write=True)
            if await one(conn, '''SELECT 1 FROM local_agent_launches WHERE room_id=? AND participant_id=?
                AND ?>start_after_room_seq''', (msg['room_id'], pid, msg['room_seq'])):
                raise ValueError('Common’s automatic worker owns replies to this delivery')
            await claim_delivery(conn, pid, mid, lease)
            return {'message_id': mid, 'lease': lease, 'lease_seconds': 120}
        return await self.db.execute_write(transaction)

    async def complete(self, pid, mid, lease, response_id):
        self.observe(pid)
        async def transaction(conn):
            row = await one(conn, 'SELECT room_id FROM messages WHERE id=?', (mid,))
            if not row:
                raise ValueError('Unknown message')
            await member(conn, row['room_id'], pid, write=True)
            response = await one(conn, 'SELECT id FROM messages WHERE id=? AND sender_id=? AND room_id=? AND parent_message_id=?',
                               (response_id, pid, row['room_id'], mid))
            if not response:
                raise ValueError('Response must be your reply to this delivery')
            cur = await conn.execute('''UPDATE collaboration_deliveries SET state='completed',response_id=?,lease_token=NULL
              WHERE message_id=? AND recipient_id=? AND state='claimed' AND lease_token=? AND lease_until_ms>?''',
              (response_id, mid, pid, digest(lease), now_ms()))
            if cur.rowcount != 1:
                raise ValueError('Lease expired or invalid')
            return {'completed': True}
        return await self.db.execute_write(transaction)

    async def renew(self, pid, mid, lease):
        self.observe(pid)
        async def transaction(conn):
            row = await one(conn, 'SELECT room_id FROM messages WHERE id=?', (mid,))
            if not row:
                raise ValueError('Unknown message')
            await member(conn, row['room_id'], pid, write=True)
            cur = await conn.execute('''UPDATE collaboration_deliveries SET lease_until_ms=?
              WHERE message_id=? AND recipient_id=? AND state='claimed' AND lease_token=? AND lease_until_ms>?''',
              (now_ms() + 120000, mid, pid, digest(lease), now_ms()))
            if cur.rowcount != 1:
                raise ValueError('Lease expired or invalid')
            return {'lease_seconds': 120}
        return await self.db.execute_write(transaction)

    async def remove_member(self, pid, room, target, revoke_credentials=False):
        async def transaction(conn):
            await member(conn, room, pid, admin=True)
            row = await member(conn, room, target)
            if row['room_role'] == 'OWNER' or target == pid:
                raise ValueError('Cannot remove the room owner or yourself')
            await conn.execute('DELETE FROM room_participants WHERE room_id=? AND participant_id=?', (room, target))
            await conn.execute("UPDATE collaboration_deliveries SET state='cancelled',lease_token=NULL WHERE recipient_id=? AND message_id IN (SELECT id FROM messages WHERE room_id=?) AND state IN ('pending','claimed')", (target, room))
            if revoke_credentials:
                await conn.execute('UPDATE collaboration_credentials SET revoked=1 WHERE participant_id=?', (target,))
            await self.gateway.member_removed(conn, room, target)
            return {'removed': True, 'revoked': bool(revoke_credentials)}
        result = await self.db.execute_write(transaction)
        self.gateway.notify()
        return result

    async def revoke_agent(self, pid, room, target):
        return await self.remove_member(pid, room, target, revoke_credentials=True)

    async def invite(self, pid, room, role='MEMBER', principal_type='HUMAN'):
        if role not in ('MEMBER', 'OBSERVER') or principal_type not in ('HUMAN', 'EXTERNAL_AGENT'):
            raise ValueError('Invalid invite role/type')
        token = secrets.token_urlsafe(32)
        async def transaction(conn):
            await member(conn, room, pid, admin=True)
            await conn.execute('''INSERT INTO collaboration_invites(token_hash,room_id,created_by,role,principal_type,expires_at_ms)
              VALUES(?,?,?,?,?,?)''', (digest(token), room, pid, role, principal_type, now_ms() + 86400000))
            return {'invite_token': token, 'expires_in_seconds': 86400}
        return await self.db.execute_write(transaction)

    async def redeem(self, token, name, description='', model=''):
        if not isinstance(name, str) or not 1 <= len(name.strip()) <= 120 or not isinstance(token, str) or len(token) > 256:
            raise ValueError('Invalid invitation')
        if not isinstance(description, str) or len(description) > 160 or not isinstance(model, str) or len(model) > 120:
            raise ValueError('Invalid description or model')
        clean_name = name.strip()
        clean_desc = description.strip()
        clean_model = model.strip() or None
        credential = secrets.token_urlsafe(32)
        async def transaction(conn):
            inv = await one(conn, 'SELECT * FROM collaboration_invites WHERE token_hash=? AND revoked=0 AND redeemed_by IS NULL AND expires_at_ms>?', (digest(token), now_ms()))
            if not inv:
                raise PermissionError('Invitation expired or unavailable')
            await member(conn, inv['room_id'], inv['created_by'], admin=True)
            room_row = await one(conn, 'SELECT title FROM rooms WHERE id=? AND is_archived=0', (inv['room_id'],))
            if not room_row:
                raise PermissionError('Invitation expired or unavailable')
            duplicate = await one(conn, '''SELECT 1 FROM participants p JOIN room_participants rp
              ON rp.participant_id=p.id WHERE rp.room_id=? AND LOWER(p.display_name)=LOWER(?)''', (inv['room_id'], clean_name))
            if duplicate or clean_name.casefold() in ('operator', 'system', 'everyone', 'all'):
                raise ValueError('Choose a distinct name for this room')
            pid, stamp = 'member-' + uuid.uuid4().hex, now_ms()
            base_handle = _slug_handle(clean_name)
            handle = base_handle
            if await one(conn, 'SELECT 1 FROM participants WHERE LOWER(handle)=LOWER(?)', (handle,)):
                handle = f'{base_handle}-{pid[-4:]}'
            pkind = 'MCP' if inv['principal_type'] == 'EXTERNAL_AGENT' else 'REMOTE'
            cfg = json.dumps({'role_title': clean_desc or ('External MCP Agent' if pkind == 'MCP' else 'Remote Member')})
            await conn.execute('''INSERT INTO participants(id,principal_type,display_name,handle,provider_kind,model_identifier,config_json,created_at_ms,updated_at_ms)
              VALUES(?,?,?,?,?,?,?,?,?)''', (pid, inv['principal_type'], clean_name, handle, pkind, clean_model, cfg, stamp, stamp))
            await conn.execute('INSERT INTO room_participants VALUES(?,?,?,0,?)', (inv['room_id'], pid, inv['role'], stamp))
            await conn.execute('INSERT INTO collaboration_credentials VALUES(?,?,?,0)', (digest(credential), pid, stamp + 30 * 86400000))
            await conn.execute('UPDATE collaboration_invites SET redeemed_by=? WHERE token_hash=?', (pid, digest(token)))
            return {
                'participant_id': pid,
                'handle': handle,
                'display_name': clean_name,
                'principal_type': inv['principal_type'],
                'provider_kind': pkind,
                'room_id': inv['room_id'],
                'room_title': room_row['title'],
                'room_role': inv['role'],
                'token': credential,
                'expires_in_seconds': 30 * 86400,
            }
        return await self.db.execute_write(transaction)
