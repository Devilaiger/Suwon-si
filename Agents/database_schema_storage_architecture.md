# Database Schema & Storage Architecture (`database.md`)

> **Authority Notice:** This document is the canonical data model and storage specification for the **Global Multi-Agent Chat & Tool-Call System**. It works in strict conjunction with [`agents.md`](./agents.md), [`production.md`](./production.md), and [`security.md`](./security.md).
>
> **Verification Notice:** All SQLite syntax, `STRICT` table definitions, `PRAGMA` directives, `JSON1` functions, and `FTS5` virtual table triggers below are aligned with official SQLite 3.38+ and `aiosqlite` documentation listed in `agents.md`.

---

## 1. Dual-Storage Architecture

This system separates **structured metadata & conversation state** from **heavy binary media and video/canvas frames**:

| Storage Tier | Technology | Stored Data | Access Pattern |
| :--- | :--- | :--- | :--- |
| **Metadata & Audit Store** | **SQLite 3 (WAL mode)** via Python `aiosqlite` | Participants (Humans, Primary AI, External AI Agents), Rooms, Messages, Tool-Call State Machine, HITL Approvals, Media Pointers, FTS5 Search Index | Single serialized async writer queue + concurrent async read connections |
| **Heavy Media & Frame Store** | **Local Filesystem** (Content-Addressed Blob Store) | Images, screenshots, audio clips, tool artifacts, high-frequency video/canvas frames | Immutable write-once files keyed by `SHA-256`, referenced by `media_blobs` in SQLite |

### Directory Layout
```text
<app_data_dir>/                  # Mode 0700 (owner-only)
├── db/                          # Mode 0700
│   ├── chat.db                  # Mode 0600 (SQLite primary database)
│   ├── chat.db-wal              # Mode 0600 (Write-Ahead Log)
│   └── chat.db-shm              # Mode 0600 (Shared-Memory index)
├── blobs/                       # Mode 0700 (Content-addressed immutable media/frames)
│   └── <sha256[0..2]>/
│       └── <sha256>             # Mode 0600 (Raw binary payload; never user filenames)
├── backups/                     # Mode 0700 (Pre-migration VACUUM INTO snapshots)
└── tmp/                         # Mode 0700 (Same-filesystem staging for atomic renames)
```

---

## 2. Connection Configuration & Concurrency Rules

### 2.1 Mandatory Connection PRAGMAs
Every `aiosqlite` connection opened by the Python `asyncio` backend MUST immediately execute:

```sql
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -64000; -- ~64 MiB page cache per primary connection
```

On database initialization (writer connection), execute:

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
```

### 2.2 Single-Writer / Multi-Reader Discipline
* **Writer Connection:** Exactly **one** dedicated `aiosqlite` connection owned by a serialized `asyncio.Queue` writer worker handles all `INSERT`, `UPDATE`, and `DELETE` transactions. This eliminates `SQLITE_BUSY` write lock contention during concurrent multi-agent streaming.
* **Reader Pool:** Read-only queries (GPUI virtualized `list()` scrollback pagination, FTS5 search, tool-call inspection) run on separate `aiosqlite` connections opened with `PRAGMA query_only = ON;` (or URI `file:chat.db?mode=ro`).
* **AI Tool Read Sandbox:** Any tool granted read access to chat history MUST use a separate read-only connection restricted via SQLite's `set_authorizer()` callback to approved tables/views only (per `security.md`).
* **Zero SQL String Interpolation:** 100% of queries MUST use parameterized bindings (`?` or `:name`).

---

## 3. Entity-Relationship Overview

```text
+------------------+       +---------------------+       +------------------+
|   participants   |<----->|  room_participants  |<----->|      rooms       |
| (HUMAN, AI, EXT) |       |  (membership/role)  |       | (threads/budgets)|
+--------+---------+       +---------------------+       +--------+---------+
         |                                                        |
         | sends                                                  | contains
         v                                                        v
+------------------+       +---------------------+       +------------------+
|     messages     |------>|     tool_calls      |------>|  tool_approvals  |
| (room_seq, text) |       | (state machine/I/O) |       | (HITL audit log) |
+--------+---------+       +----------+----------+       +------------------+
         |                            |
         | triggers                   | attaches
         v                            v
+------------------+       +---------------------+       +------------------+
|   messages_fts   |       |    message_media    |------>|   media_blobs    |
|  (FTS5 search)   |       | (display name/kind) |       | (SHA-256 on FS)  |
+------------------+       +---------------------+       +------------------+
```

---

## 4. Canonical SQLite Schema (Version 1)

> **SQLite `STRICT` Table Compliance:** All relational tables use `STRICT` typing (`INTEGER`, `TEXT`, `REAL`, `BLOB`). Booleans are stored as `INTEGER` (`0` or `1`) with `CHECK` constraints; timestamps are stored as `INTEGER` Unix epoch milliseconds (`created_at_ms`); JSON columns are stored as `TEXT` validated by `CHECK(json_valid(...))`.

```sql
-- =============================================================================
-- Schema Version: 1
-- Engine: SQLite 3.38+ (WAL Mode, STRICT tables, JSON1, FTS5)
-- =============================================================================

PRAGMA foreign_keys = ON;

-- -----------------------------------------------------------------------------
-- 1. Schema Migrations Tracking
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS schema_migrations (
    version         INTEGER PRIMARY KEY,
    name            TEXT    NOT NULL,
    checksum_sha256 TEXT    NOT NULL,
    applied_at_ms   INTEGER NOT NULL
) STRICT;

-- -----------------------------------------------------------------------------
-- 2. Participants (Humans, Primary AI, External/Peer AI Agents, System)
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS participants (
    id                  TEXT    PRIMARY KEY, -- UUIDv7 / ULID
    principal_type      TEXT    NOT NULL CHECK (
                            principal_type IN ('HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM')
                        ),
    display_name        TEXT    NOT NULL,
    handle              TEXT    NOT NULL UNIQUE, -- e.g. '@user', '@core-ai', '@research-agent'
    provider_kind       TEXT    NOT NULL DEFAULT 'LOCAL', -- e.g. 'LOCAL', 'OPENAI', 'ANTHROPIC', 'GEMINI', 'MCP', 'CUSTOM_GRPC'
    model_identifier    TEXT,                             -- Optional model/version tag
    tool_allowlist_json TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(tool_allowlist_json)),
    config_json         TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(config_json)), -- Never store secrets here!
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at_ms       INTEGER NOT NULL,
    updated_at_ms       INTEGER NOT NULL
) STRICT;

-- -----------------------------------------------------------------------------
-- 3. Rooms (Global Chat Threads & Orchestration Budgets)
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS rooms (
    id                          TEXT    PRIMARY KEY, -- UUIDv7
    title                       TEXT    NOT NULL,
    room_kind                   TEXT    NOT NULL DEFAULT 'MULTI_AGENT' CHECK (
                                    room_kind IN ('DIRECT', 'MULTI_AGENT', 'GLOBAL_CHANNEL')
                                ),
    max_consecutive_agent_hops  INTEGER NOT NULL DEFAULT 8  CHECK (max_consecutive_agent_hops BETWEEN 1 AND 100),
    max_tool_calls_per_turn     INTEGER NOT NULL DEFAULT 12 CHECK (max_tool_calls_per_turn BETWEEN 0 AND 200),
    is_archived                 INTEGER NOT NULL DEFAULT 0  CHECK (is_archived IN (0, 1)),
    metadata_json               TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)),
    created_at_ms               INTEGER NOT NULL,
    updated_at_ms               INTEGER NOT NULL
) STRICT;

-- -----------------------------------------------------------------------------
-- 4. Room Participants (Membership & Per-Room Controls)
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS room_participants (
    room_id         TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    participant_id  TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    room_role       TEXT    NOT NULL DEFAULT 'MEMBER' CHECK (
                        room_role IN ('OWNER', 'MODERATOR', 'MEMBER', 'OBSERVER')
                    ),
    can_invoke_tools INTEGER NOT NULL DEFAULT 1 CHECK (can_invoke_tools IN (0, 1)),
    joined_at_ms    INTEGER NOT NULL,
    PRIMARY KEY (room_id, participant_id)
) STRICT;

-- -----------------------------------------------------------------------------
-- 5. Messages (Ordered Timeline Events for GPUI Virtualized list())
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS messages (
    id                  TEXT    PRIMARY KEY, -- UUIDv7
    room_id             TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    room_seq            INTEGER NOT NULL,    -- Strictly monotonic per room (1, 2, 3...) for O(1) GPUI list() indexing
    sender_id           TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    sender_type         TEXT    NOT NULL CHECK (
                            sender_type IN ('HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM')
                        ), -- Denormalized immutable provenance snapshot at send time
    parent_message_id   TEXT    REFERENCES messages(id) ON DELETE SET NULL,
    message_kind        TEXT    NOT NULL DEFAULT 'TEXT' CHECK (
                            message_kind IN ('TEXT', 'TOOL_BUNDLE', 'MEDIA', 'SYSTEM_EVENT')
                        ),
    status              TEXT    NOT NULL DEFAULT 'STREAMING' CHECK (
                            status IN ('STREAMING', 'COMPLETED', 'INTERRUPTED', 'FAILED')
                        ),
    content_text        TEXT    NOT NULL DEFAULT '',
    metadata_json       TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)), -- token usage, latency, citations
    trace_id            TEXT    NOT NULL, -- gRPC x-trace-id correlation
    created_at_ms       INTEGER NOT NULL,
    updated_at_ms       INTEGER NOT NULL,
    UNIQUE (room_id, room_seq)
) STRICT;

-- -----------------------------------------------------------------------------
-- 6. Tool Calls (First-Class Structured Input/Output & State Machine)
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS tool_calls (
    id                  TEXT    PRIMARY KEY, -- UUIDv7
    room_id             TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    message_id          TEXT    NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    caller_id           TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    tool_name           TEXT    NOT NULL,
    risk_tier           TEXT    NOT NULL CHECK (
                            risk_tier IN ('TIER_0_READ_SAFE', 'TIER_1_MUTATING', 'TIER_2_PRIVILEGED')
                        ),
    state               TEXT    NOT NULL CHECK (
                            state IN (
                                'REQUESTED',
                                'VALIDATED',
                                'AWAITING_HUMAN_APPROVAL',
                                'RUNNING',
                                'COMPLETED',
                                'FAILED',
                                'DENIED',
                                'TIMED_OUT',
                                'CANCELLED'
                            )
                        ),
    args_json           TEXT    NOT NULL CHECK (json_valid(args_json)),
    args_sha256         TEXT    NOT NULL, -- Canonical SHA-256 hash bound to HITL approval integrity
    output_json         TEXT    CHECK (output_json IS NULL OR json_valid(output_json)),
    error_json          TEXT    CHECK (error_json IS NULL OR json_valid(error_json)),
    exit_code           INTEGER,
    duration_ms         INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    trace_id            TEXT    NOT NULL,
    requested_at_ms     INTEGER NOT NULL,
    started_at_ms       INTEGER,
    finished_at_ms      INTEGER
) STRICT;

-- -----------------------------------------------------------------------------
-- 7. Tool Approvals (Immutable Human-in-the-Loop Security Audit Log)
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS tool_approvals (
    id                      TEXT    PRIMARY KEY, -- UUIDv7
    tool_call_id            TEXT    NOT NULL REFERENCES tool_calls(id) ON DELETE CASCADE,
    args_sha256             TEXT    NOT NULL, -- Must match tool_calls.args_sha256 before execution
    approver_id             TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    decision                TEXT    NOT NULL CHECK (decision IN ('APPROVED', 'DENIED', 'APPROVED_SESSION')),
    reason                  TEXT,
    decided_at_ms           INTEGER NOT NULL
) STRICT;

-- -----------------------------------------------------------------------------
-- 8. Media Blobs (Content-Addressed Local Filesystem Registry)
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS media_blobs (
    sha256              TEXT    PRIMARY KEY, -- 64-char lowercase hex digest
    rel_path            TEXT    NOT NULL UNIQUE, -- Strictly 'blobs/<prefix>/<sha256>'
    mime_type           TEXT    NOT NULL,
    byte_size           INTEGER NOT NULL CHECK (byte_size >= 0),
    width               INTEGER CHECK (width IS NULL OR width > 0),
    height              INTEGER CHECK (height IS NULL OR height > 0),
    duration_ms         INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    metadata_json       TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)),
    created_at_ms       INTEGER NOT NULL,
    last_accessed_at_ms INTEGER NOT NULL
) STRICT;

-- -----------------------------------------------------------------------------
-- 9. Message & Tool Media Attachments (Links Messages/Tool Outputs to Blobs)
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS message_media (
    id                  TEXT    PRIMARY KEY, -- UUIDv7
    message_id          TEXT    NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    tool_call_id        TEXT    REFERENCES tool_calls(id) ON DELETE CASCADE, -- NULL if direct chat attachment
    blob_sha256         TEXT    NOT NULL REFERENCES media_blobs(sha256) ON DELETE RESTRICT,
    media_kind          TEXT    NOT NULL CHECK (
                            media_kind IN ('IMAGE', 'VIDEO_FRAME', 'AUDIO', 'ATTACHMENT', 'TOOL_ARTIFACT')
                        ),
    display_filename    TEXT    NOT NULL, -- Inert display label only; NEVER used for filesystem paths
    sort_order          INTEGER NOT NULL DEFAULT 0,
    created_at_ms       INTEGER NOT NULL
) STRICT;

-- -----------------------------------------------------------------------------
-- 10. Full-Text Search Index (FTS5 External Content Table on messages)
-- -----------------------------------------------------------------------------
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    content_text,
    content='messages',
    content_rowid='rowid',
    tokenize='unicode61'
);

CREATE TRIGGER IF NOT EXISTS messages_ai AFTER INSERT ON messages BEGIN
    INSERT INTO messages_fts(rowid, content_text) VALUES (new.rowid, new.content_text);
END;

CREATE TRIGGER IF NOT EXISTS messages_ad AFTER DELETE ON messages BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, content_text)
    VALUES ('delete', old.rowid, old.content_text);
END;

CREATE TRIGGER IF NOT EXISTS messages_au AFTER UPDATE OF content_text ON messages BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, content_text)
    VALUES ('delete', old.rowid, old.content_text);
    INSERT INTO messages_fts(rowid, content_text)
    VALUES (new.rowid, new.content_text);
END;
```

---

## 5. Indexing Strategy & Core Query Patterns

```sql
-- Fast virtualized chat scrollback pagination in GPUI (by room_id + room_seq)
CREATE INDEX IF NOT EXISTS idx_messages_room_seq
    ON messages (room_id, room_seq DESC);

-- Trace correlation and status recovery on crash restart
CREATE INDEX IF NOT EXISTS idx_messages_trace
    ON messages (trace_id);

CREATE INDEX IF NOT EXISTS idx_messages_streaming
    ON messages (status) WHERE status = 'STREAMING';

-- Hydrating tool-call cards attached to messages and pending HITL approvals
CREATE INDEX IF NOT EXISTS idx_tool_calls_message
    ON tool_calls (message_id, requested_at_ms ASC);

CREATE INDEX IF NOT EXISTS idx_tool_calls_pending
    ON tool_calls (room_id, state)
    WHERE state IN ('REQUESTED', 'VALIDATED', 'AWAITING_HUMAN_APPROVAL', 'RUNNING');

CREATE INDEX IF NOT EXISTS idx_tool_approvals_call
    ON tool_approvals (tool_call_id, decided_at_ms DESC);

-- Media attachment lookup and orphan blob GC scans
CREATE INDEX IF NOT EXISTS idx_message_media_msg
    ON message_media (message_id, sort_order ASC);

CREATE INDEX IF NOT EXISTS idx_message_media_blob
    ON message_media (blob_sha256);

-- Sidebar room sorting by recent activity
CREATE INDEX IF NOT EXISTS idx_rooms_updated
    ON rooms (is_archived, updated_at_ms DESC);
```

### Critical Query Patterns
1. **GPUI Virtualized Timeline Pagination (Cursor-Based):**
   Fetch pages using `WHERE room_id = ? AND room_seq < ? ORDER BY room_seq DESC LIMIT ?`. Never use `OFFSET` on large chat threads.
2. **Crash Recovery on Startup:**
   On backend boot, query `WHERE status = 'STREAMING'` on `messages` and `WHERE state = 'RUNNING'` on `tool_calls`, transitioning orphaned records cleanly to `INTERRUPTED` / `FAILED` before accepting new RPCs.
3. **Full-Text Search:**
   ```sql
   SELECT m.id, m.room_id, m.room_seq, m.sender_id,
          snippet(messages_fts, 0, '[', ']', '...', 16) AS match_snippet
   FROM messages_fts
   JOIN messages m ON m.rowid = messages_fts.rowid
   WHERE messages_fts MATCH ?
   ORDER BY rank
   LIMIT 50;
   ```

---

## 6. Local Filesystem Blob Store Protocol (Heavy Media & Frames)

Heavy media (screenshots, images, audio, attachments, and high-frequency canvas/video frames) MUST NOT be stored as SQLite `BLOB`s or embedded inside chat Protobuf messages.

### 6.1 Atomic Ingestion Pipeline
1. **Quota & Validation Check:** Verify available disk headroom and validate magic bytes, MIME type, byte-size cap, and max image dimensions (per `security.md` to block decompression bombs).
2. **Stream to Staging:** Write bytes to `<app_data_dir>/tmp/<uuid>.part` while incrementally computing `SHA-256`.
3. **Flush & Atomic Commit:** Call `fsync()` on the staged file, verify permissions (`0600`), and atomically move it via `os.replace()` to `<app_data_dir>/blobs/<sha256[0..2]>/<sha256>`.
4. **Register Metadata:** Insert (or `ON CONFLICT(sha256) DO UPDATE SET last_accessed_at_ms = excluded.last_accessed_at_ms`) into `media_blobs`, then insert the reference row into `message_media`.
5. **Emit gRPC Pointer:** Return a lightweight `MediaRef` (`sha256`, `rel_path`, `mime_type`, `byte_size`, `width`, `height`) to the Rust GPUI frontend, which decodes textures off the UI thread.

### 6.2 Garbage Collection (Mark-and-Sweep)
* Periodically run a background maintenance task finding unreferenced blobs older than the retention grace window (e.g., 24 hours):
  ```sql
  SELECT sha256, rel_path
  FROM media_blobs b
  WHERE b.last_accessed_at_ms < ?
    AND NOT EXISTS (
        SELECT 1 FROM message_media mm WHERE mm.blob_sha256 = b.sha256
    );
  ```
* Delete the `media_blobs` row inside a write transaction first (ensuring `ON DELETE RESTRICT` catches any concurrent new reference), then unlink the corresponding filesystem file.

---

## 7. Migrations, Maintenance & Backup Runbook

1. **Pre-Migration Backup:** Before running any new SQL migration, create a consistent online snapshot using SQLite's native `VACUUM INTO '<app_data_dir>/backups/chat_v<N>_<ts>.db';` (never raw-copy a live WAL database).
2. **Transactional Migrations:** Apply each versioned `.sql` migration inside `BEGIN IMMEDIATE ... COMMIT`, record it in `schema_migrations`, and update `PRAGMA user_version = <N>;`.
3. **Idle Maintenance:** Run `PRAGMA wal_checkpoint(PASSIVE);` during idle periods to prevent unbounded `-wal` growth, and run `PRAGMA optimize;` on graceful shutdown.
4. **Secret Exclusion:** API keys, OAuth tokens, and session secrets MUST NEVER be stored in `participants.config_json`, `messages`, or `tool_calls`. Use the OS keychain exclusively (see `security.md`).

---

## 8. Frontend Persistence Extensions (Separated Thinking & Web AI Auth State)

1. **`local_conversation_exchanges` Additive Columns:** Stores `thinking_content TEXT NOT NULL DEFAULT ''`, `generation_status TEXT NOT NULL DEFAULT 'completed'`, `tool_calls_json TEXT NOT NULL DEFAULT '[]'`, and `provider_metadata_json TEXT NOT NULL DEFAULT ''` alongside `assistant_text`. Prompt memory replay (`load_completed_local_exchanges`) reads ONLY `assistant_text` so internal model reasoning never leaks into subsequent turn context.
2. **`messages.metadata_json` Separated Channels:** Stores `thinking_content`, `generation_status`, `tool_calls_info`, `tool_results_info`, and `provider_metadata` via backward-compatible `#[serde(default)]` fields without overloading `content_text`.
3. **`provider_auth_records`:** Persists non-secret session verification metadata (`auth_status`, `last_verified_at_ms`, `verification_method`, `session_validity_info`) independently from transient Chromium runtime, JS bridge, and `WindowVisibility` (`Hidden`/`Visible`) preferences.

## Collaboration extension (2026-12-01)

The room-scoped HTTP/MCP service and its additive SQLite migration are documented in
[collaboration_operations.txt](./collaboration_operations.txt). The existing owner gRPC
channel remains authenticated and loopback-only. Remote clients use a separate HTTPS
reverse-proxy boundary with dedicated revocable room credentials; they receive no owner
IPC credential or tool approval authority. The mTLS requirement for remote gRPC is unchanged.
Gmail credentials are injected into the host process, never persisted in chat or source.
One host owns each room's history; this extension does not implement peer-to-peer replication.
Local provider replies retain their database parent ID. The operator-only publication
operation validates the saved author, room, completion state and hop budget before routing
mentions idempotently. Credentials for remote agents cannot impersonate local providers.
See the operations document for deployment prerequisites, tests and unfinished integrations.
