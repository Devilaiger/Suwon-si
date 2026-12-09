"""
Global Chat & Tool-Call System — Database Layer (SQLite WAL mode + STRICT tables)
Governed by: Agents/database_schema_storage_architecture.md
"""

import os
import json
import time
import uuid
import asyncio
import aiosqlite
from typing import List, Dict, Any, Optional

DB_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data", "db")
DB_PATH = os.path.join(DB_DIR, "chat.db")

SCHEMA_SQL = """
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_migrations (
    version         INTEGER PRIMARY KEY,
    name            TEXT    NOT NULL,
    checksum_sha256 TEXT    NOT NULL,
    applied_at_ms   INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS participants (
    id                  TEXT    PRIMARY KEY,
    principal_type      TEXT    NOT NULL CHECK (principal_type IN ('HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM')),
    display_name        TEXT    NOT NULL,
    handle              TEXT    NOT NULL UNIQUE,
    provider_kind       TEXT    NOT NULL DEFAULT 'LOCAL',
    model_identifier    TEXT,
    tool_allowlist_json TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(tool_allowlist_json)),
    config_json         TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(config_json)),
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at_ms       INTEGER NOT NULL,
    updated_at_ms       INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS rooms (
    id                          TEXT    PRIMARY KEY,
    title                       TEXT    NOT NULL,
    room_kind                   TEXT    NOT NULL DEFAULT 'MULTI_AGENT' CHECK (room_kind IN ('DIRECT', 'MULTI_AGENT', 'GLOBAL_CHANNEL')),
    max_consecutive_agent_hops  INTEGER NOT NULL DEFAULT 8  CHECK (max_consecutive_agent_hops BETWEEN 1 AND 100),
    max_tool_calls_per_turn     INTEGER NOT NULL DEFAULT 12 CHECK (max_tool_calls_per_turn BETWEEN 0 AND 200),
    is_archived                 INTEGER NOT NULL DEFAULT 0  CHECK (is_archived IN (0, 1)),
    metadata_json               TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)),
    created_at_ms               INTEGER NOT NULL,
    updated_at_ms               INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS room_participants (
    room_id         TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    participant_id  TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    room_role       TEXT    NOT NULL DEFAULT 'MEMBER' CHECK (room_role IN ('OWNER', 'MODERATOR', 'MEMBER', 'OBSERVER')),
    can_invoke_tools INTEGER NOT NULL DEFAULT 1 CHECK (can_invoke_tools IN (0, 1)),
    joined_at_ms    INTEGER NOT NULL,
    PRIMARY KEY (room_id, participant_id)
) STRICT;

CREATE TABLE IF NOT EXISTS messages (
    id                  TEXT    PRIMARY KEY,
    room_id             TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    room_seq            INTEGER NOT NULL,
    sender_id           TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    sender_type         TEXT    NOT NULL CHECK (sender_type IN ('HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM')),
    parent_message_id   TEXT    REFERENCES messages(id) ON DELETE SET NULL,
    message_kind        TEXT    NOT NULL DEFAULT 'TEXT' CHECK (message_kind IN ('TEXT', 'TOOL_BUNDLE', 'MEDIA', 'SYSTEM_EVENT')),
    status              TEXT    NOT NULL DEFAULT 'STREAMING' CHECK (status IN ('STREAMING', 'COMPLETED', 'INTERRUPTED', 'FAILED')),
    content_text        TEXT    NOT NULL DEFAULT '',
    metadata_json       TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)),
    trace_id            TEXT    NOT NULL,
    created_at_ms       INTEGER NOT NULL,
    updated_at_ms       INTEGER NOT NULL,
    UNIQUE (room_id, room_seq)
) STRICT;

CREATE TABLE IF NOT EXISTS tool_calls (
    id                  TEXT    PRIMARY KEY,
    room_id             TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    message_id          TEXT    NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    caller_id           TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    tool_name           TEXT    NOT NULL,
    risk_tier           TEXT    NOT NULL CHECK (risk_tier IN ('TIER_0_READ_SAFE', 'TIER_1_MUTATING', 'TIER_2_PRIVILEGED')),
    state               TEXT    NOT NULL CHECK (state IN ('REQUESTED', 'VALIDATED', 'AWAITING_HUMAN_APPROVAL', 'RUNNING', 'COMPLETED', 'FAILED', 'DENIED', 'TIMED_OUT', 'CANCELLED')),
    args_json           TEXT    NOT NULL CHECK (json_valid(args_json)),
    args_sha256         TEXT    NOT NULL,
    output_json         TEXT    CHECK (output_json IS NULL OR json_valid(output_json)),
    error_json          TEXT    CHECK (error_json IS NULL OR json_valid(error_json)),
    exit_code           INTEGER,
    duration_ms         INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    trace_id            TEXT    NOT NULL,
    requested_at_ms     INTEGER NOT NULL,
    started_at_ms       INTEGER,
    finished_at_ms      INTEGER
) STRICT;

CREATE TABLE IF NOT EXISTS tool_approvals (
    id                      TEXT    PRIMARY KEY,
    tool_call_id            TEXT    NOT NULL REFERENCES tool_calls(id) ON DELETE CASCADE,
    args_sha256             TEXT    NOT NULL,
    approver_id             TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    decision                TEXT    NOT NULL CHECK (decision IN ('APPROVED', 'DENIED', 'APPROVED_SESSION')),
    reason                  TEXT,
    decided_at_ms           INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS media_blobs (
    sha256              TEXT    PRIMARY KEY,
    rel_path            TEXT    NOT NULL UNIQUE,
    mime_type           TEXT    NOT NULL,
    byte_size           INTEGER NOT NULL CHECK (byte_size >= 0),
    width               INTEGER CHECK (width IS NULL OR width > 0),
    height              INTEGER CHECK (height IS NULL OR height > 0),
    duration_ms         INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    metadata_json       TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)),
    created_at_ms       INTEGER NOT NULL,
    last_accessed_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS message_media (
    id                  TEXT    PRIMARY KEY,
    message_id          TEXT    NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    tool_call_id        TEXT    REFERENCES tool_calls(id) ON DELETE CASCADE,
    blob_sha256         TEXT    NOT NULL REFERENCES media_blobs(sha256) ON DELETE RESTRICT,
    media_kind          TEXT    NOT NULL CHECK (media_kind IN ('IMAGE', 'VIDEO_FRAME', 'AUDIO', 'ATTACHMENT', 'TOOL_ARTIFACT')),
    display_filename    TEXT    NOT NULL,
    sort_order          INTEGER NOT NULL DEFAULT 0,
    created_at_ms       INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_messages_room_seq ON messages (room_id, room_seq DESC);
CREATE INDEX IF NOT EXISTS idx_messages_trace ON messages (trace_id);
CREATE INDEX IF NOT EXISTS idx_messages_streaming ON messages (status) WHERE status = 'STREAMING';
CREATE INDEX IF NOT EXISTS idx_tool_calls_message ON tool_calls (message_id, requested_at_ms ASC);
CREATE INDEX IF NOT EXISTS idx_tool_calls_pending ON tool_calls (room_id, state) WHERE state IN ('REQUESTED', 'VALIDATED', 'AWAITING_HUMAN_APPROVAL', 'RUNNING');
CREATE INDEX IF NOT EXISTS idx_tool_approvals_call ON tool_approvals (tool_call_id, decided_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_message_media_msg ON message_media (message_id, sort_order ASC);
CREATE INDEX IF NOT EXISTS idx_rooms_updated ON rooms (is_archived, updated_at_ms DESC);
"""

class DatabaseManager:
    """
    Single-writer async queue worker + multi-reader connection manager.
    Complies strictly with database.md section 2.
    """
    def __init__(self, db_path: str = DB_PATH):
        self.db_path = db_path
        self._write_queue = asyncio.Queue(maxsize=256)
        self._worker_task: Optional[asyncio.Task] = None
        self._writer_conn: Optional[aiosqlite.Connection] = None
        self._running = False
        self._accepting = False

    async def _init_connection(self, conn: aiosqlite.Connection, is_writer: bool = False):
        await conn.execute("PRAGMA foreign_keys = ON;")
        await conn.execute("PRAGMA busy_timeout = 5000;")
        await conn.execute("PRAGMA temp_store = MEMORY;")
        await conn.execute("PRAGMA cache_size = -64000;")
        if is_writer:
            await conn.execute("PRAGMA journal_mode = WAL;")
            await conn.execute("PRAGMA synchronous = NORMAL;")

    async def start(self):
        os.makedirs(os.path.dirname(self.db_path), exist_ok=True)
        self._writer_conn = await aiosqlite.connect(self.db_path)
        await self._init_connection(self._writer_conn, is_writer=True)
        await self._writer_conn.executescript(SCHEMA_SQL)
        await self._writer_conn.commit()
        await self._writer_conn.executescript("""
            CREATE TABLE IF NOT EXISTS message_nonces (
                sender_id TEXT NOT NULL REFERENCES participants(id),
                room_id TEXT NOT NULL REFERENCES rooms(id),
                nonce TEXT NOT NULL,
                message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
                PRIMARY KEY(sender_id, room_id, nonce)
            ) STRICT;
        """)

        self._running = True
        self._accepting = True
        self._worker_task = asyncio.create_task(self._writer_loop())
        await self._seed_defaults()
        await self.recover_orphaned_state()

    async def close(self):
        self._accepting = False
        await self._write_queue.join()
        self._running = False
        if self._worker_task:
            self._worker_task.cancel()
            try:
                await self._worker_task
            except asyncio.CancelledError:
                pass
        if self._writer_conn:
            await self._writer_conn.execute("PRAGMA optimize;")
            await self._writer_conn.close()

    async def _writer_loop(self):
        while self._running:
            try:
                sql, params, fut = await self._write_queue.get()
                try:
                    if callable(sql):
                        await self._writer_conn.execute("BEGIN IMMEDIATE")
                        result = await sql(self._writer_conn)
                    else:
                        cursor = await self._writer_conn.execute(sql, params)
                        result = cursor.rowcount
                    await self._writer_conn.commit()
                    if not fut.done():
                        fut.set_result(result)
                except Exception as e:
                    await self._writer_conn.rollback()
                    if not fut.done():
                        fut.set_exception(type(e)(str(e)))
                finally:
                    self._write_queue.task_done()
            except asyncio.CancelledError:
                break
            except Exception as e:
                print(f"[-] DB Writer Loop Exception: {e}")

    async def execute_write(self, sql: str, params: tuple = ()) -> Any:
        if not self._accepting:
            raise RuntimeError("Database is shutting down")
        fut = asyncio.get_running_loop().create_future()
        self._write_queue.put_nowait((sql, params, fut))
        return await asyncio.shield(fut)

    async def fetch_all(self, sql: str, params: tuple = ()) -> List[sqlite3_Row_dict := Dict[str, Any]]:
        conn = await aiosqlite.connect(self.db_path)
        await self._init_connection(conn, is_writer=False)
        await conn.execute("PRAGMA query_only = ON")
        conn.row_factory = aiosqlite.Row
        try:
            async with conn.execute(sql, params) as cursor:
                rows = await cursor.fetchall()
                return [dict(r) for r in rows]
        finally:
            await conn.close()

    async def fetch_one(self, sql: str, params: tuple = ()) -> Optional[Dict[str, Any]]:
        rows = await self.fetch_all(sql, params)
        return rows[0] if rows else None

    async def _seed_defaults(self):
        now_ms = int(time.time() * 1000)
        json_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data", "participants.json")
        participants = []
        if os.path.exists(json_path):
            try:
                with open(json_path, "r", encoding="utf-8") as f:
                    participants_data = json.load(f)
                    for p in participants_data:
                        participants.append((
                            p.get("id", str(uuid.uuid4())),
                            p.get("principal_type", "EXTERNAL_AGENT"),
                            p.get("display_name", "Agent"),
                            p.get("handle", "@agent"),
                            p.get("provider_kind", "LOCAL"),
                            p.get("model_identifier"),
                            json.dumps(p.get("tools", []))
                        ))
            except Exception as e:
                print(f"[-] Note loading participants.json: {e}")

        # Fallback if no file
        if not participants:
            participants = [
                ("user-primary", "HUMAN", "Operator", "@user", "LOCAL", None, '["*"]'),
                ("orchestrator-main", "PRIMARY_AI", "Primary Orchestrator", "@core-ai", "LOCAL", "primary-model", '["calc", "web_search", "browser_task", "local_gpu_task", "system_status"]')
            ]

        # Sync participants into SQLite
        for pid, ptype, name, handle, provider, model, tools in participants:
            await self.execute_write(
                """INSERT INTO participants (id, principal_type, display_name, handle, provider_kind, model_identifier, tool_allowlist_json, created_at_ms, updated_at_ms)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                   ON CONFLICT(handle) DO UPDATE SET
                   display_name = excluded.display_name,
                   principal_type = excluded.principal_type,
                   provider_kind = excluded.provider_kind,
                   model_identifier = excluded.model_identifier,
                   tool_allowlist_json = excluded.tool_allowlist_json,
                   updated_at_ms = excluded.updated_at_ms""",
                (pid, ptype, name, handle, provider, model, tools, now_ms, now_ms)
            )

        # Default Room
        default_room_id = "room-global-control"
        await self.execute_write(
            """INSERT OR IGNORE INTO rooms (id, title, room_kind, max_consecutive_agent_hops, max_tool_calls_per_turn, created_at_ms, updated_at_ms)
               VALUES (?, ?, 'MULTI_AGENT', 8, 12, ?, ?)""",
            (default_room_id, "Launch room", now_ms, now_ms)
        )

        # On a fresh start, only the human operator is in the room. AI teammates are added only when user invites them.
        await self.execute_write(
            """INSERT OR IGNORE INTO room_participants (room_id, participant_id, room_role, can_invoke_tools, joined_at_ms)
               SELECT ?, id, 'OWNER', 1, ? FROM participants WHERE principal_type = 'HUMAN' AND handle = '@user'""",
            (default_room_id, now_ms)
        )

    async def recover_orphaned_state(self):
        now_ms = int(time.time() * 1000)
        await self.execute_write(
            "UPDATE messages SET status = 'INTERRUPTED', updated_at_ms = ? WHERE status = 'STREAMING'",
            (now_ms,)
        )
        await self.execute_write(
            "UPDATE tool_calls SET state = 'FAILED', error_json = json('{\"error\": \"Process restarted during execution\"}'), finished_at_ms = ? WHERE state = 'RUNNING'",
            (now_ms,)
        )

    async def register_new_participant(
        self,
        display_name: str,
        handle: str,
        principal_type: str = "EXTERNAL_AGENT",
        provider_kind: str = "LOCAL",
        model_identifier: Optional[str] = None,
        tools: Optional[List[str]] = None
    ) -> Dict[str, Any]:
        now_ms = int(time.time() * 1000)
        clean_handle = handle if handle.startswith("@") else f"@{handle}"
        pid = f"agent-{uuid.uuid4().hex[:8]}"
        tools_json = json.dumps(tools or [])

        await self.execute_write(
            """INSERT INTO participants (id, principal_type, display_name, handle, provider_kind, model_identifier, tool_allowlist_json, created_at_ms, updated_at_ms)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
""",
            (pid, principal_type, display_name, clean_handle, provider_kind, model_identifier, tools_json, now_ms, now_ms)
        )

        default_room_id = "room-global-control"
        await self.execute_write(
            """INSERT OR IGNORE INTO room_participants (room_id, participant_id, room_role, can_invoke_tools, joined_at_ms)
               SELECT ?, id, 'MEMBER', 1, ? FROM participants WHERE handle = ?""",
            (default_room_id, now_ms, clean_handle)
        )

        return await self.fetch_one("SELECT * FROM participants WHERE handle = ?", (clean_handle,))

    async def get_next_room_seq(self, room_id: str) -> int:
        row = await self.fetch_one("SELECT COALESCE(MAX(room_seq), 0) + 1 AS next_seq FROM messages WHERE room_id = ?", (room_id,))
        return row["next_seq"] if row else 1


    async def require_member(self, room_id, principal_id, write=False):
        row = await self.fetch_one("""SELECT rp.* FROM room_participants rp
            JOIN participants p ON p.id = rp.participant_id
            JOIN rooms r ON r.id = rp.room_id
            WHERE rp.room_id = ? AND rp.participant_id = ? AND p.is_active = 1
            AND r.is_archived = 0""", (room_id, principal_id))
        if not row or (write and row["room_role"] == "OBSERVER"):
            raise PermissionError("Room access denied")
        return row

    async def insert_message(self, room_id, sender_id, sender_type, content, trace_id,
                             status="COMPLETED", nonce=None):
        async def transaction(conn):
            if nonce:
                async with conn.execute("SELECT message_id FROM message_nonces WHERE sender_id=? AND room_id=? AND nonce=?",
                                        (sender_id, room_id, nonce)) as cur:
                    existing = await cur.fetchone()
                if existing:
                    return None
            async with conn.execute("SELECT COALESCE(MAX(room_seq),0)+1 FROM messages WHERE room_id=?", (room_id,)) as cur:
                seq = (await cur.fetchone())[0]
            mid, now = str(uuid.uuid4()), int(time.time()*1000)
            await conn.execute("""INSERT INTO messages
                (id,room_id,room_seq,sender_id,sender_type,message_kind,status,content_text,trace_id,created_at_ms,updated_at_ms)
                VALUES(?,?,?,?,?,'TEXT',?,?,?,?,?)""",
                (mid,room_id,seq,sender_id,sender_type,status,content,trace_id,now,now))
            if nonce:
                await conn.execute("INSERT INTO message_nonces VALUES(?,?,?,?)", (sender_id,room_id,nonce,mid))
            return mid, seq, now
        return await self.execute_write(transaction)
