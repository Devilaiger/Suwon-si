-- Suwon-si built-in DeepSeek Harness engine — additive storage (migration 1005).
--
-- The room-scoped delivery schema cannot represent a standalone Harness run: a
-- room run needs a room, a message and a Delivery row, while a Harness run is
-- owner-scoped and private. These tables add the owner-scoped records the
-- existing schema cannot express, and reuse the existing participants, rooms
-- and messages tables for identity and room linkage.
--
-- Every credential is referenced by name. No secret is stored in this database.
-- The reference names an entry in the OS credential store.

-- One configured inference provider. Each provider the operator uses is a
-- separate row with its own dialect, endpoint, model list and credential
-- reference. Nothing here selects a provider implicitly.
CREATE TABLE IF NOT EXISTS harness_providers (
    id                TEXT    PRIMARY KEY,
    owner_id          TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    route_key         TEXT    NOT NULL,
    display_name      TEXT    NOT NULL,
    api               TEXT    NOT NULL,
    base_url          TEXT    NOT NULL,
    models_json       TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(models_json)),
    credential_ref    TEXT,
    compat_json       TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(compat_json)),
    is_enabled        INTEGER NOT NULL DEFAULT 1 CHECK (is_enabled IN (0, 1)),
    created_at_ms     INTEGER NOT NULL,
    updated_at_ms     INTEGER NOT NULL,
    UNIQUE (owner_id, route_key)
) STRICT;

-- One independently configured Harness agent.
CREATE TABLE IF NOT EXISTS harness_agents (
    id                  TEXT    PRIMARY KEY,
    owner_id            TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    display_name        TEXT    NOT NULL,
    provider_id         TEXT    NOT NULL REFERENCES harness_providers(id) ON DELETE RESTRICT,
    model_id            TEXT    NOT NULL,
    workspace_path      TEXT    NOT NULL,
    instructions        TEXT    NOT NULL DEFAULT '',
    skills_json         TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(skills_json)),
    tool_allowlist_json TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(tool_allowlist_json)),
    approval_policy     TEXT    NOT NULL DEFAULT 'ask'
                        CHECK (approval_policy IN ('never', 'ask', 'always')),
    is_enabled          INTEGER NOT NULL DEFAULT 1 CHECK (is_enabled IN (0, 1)),
    created_at_ms       INTEGER NOT NULL,
    updated_at_ms       INTEGER NOT NULL,
    UNIQUE (owner_id, display_name)
) STRICT;

-- Binding between a Harness agent and an engine session. The engine session id
-- is the upstream session identity. The binding records who owns it, which
-- agent and scope it belongs to, and the workspace it is confined to.
CREATE TABLE IF NOT EXISTS harness_sessions (
    id                TEXT    PRIMARY KEY,
    owner_id          TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    agent_id          TEXT    NOT NULL REFERENCES harness_agents(id) ON DELETE CASCADE,
    scope             TEXT    NOT NULL CHECK (scope IN ('STANDALONE', 'ROOM')),
    room_id           TEXT    REFERENCES rooms(id) ON DELETE CASCADE,
    engine_session_id TEXT    NOT NULL,
    provider_route    TEXT    NOT NULL,
    model_id          TEXT    NOT NULL,
    workspace_path    TEXT    NOT NULL,
    created_at_ms     INTEGER NOT NULL,
    updated_at_ms     INTEGER NOT NULL
) STRICT;

-- One execution of a Harness agent. A standalone run has no room. A delegated
-- room run carries the room, the calling participant and the parent message so
-- the result can be published once, under the caller's identity.
CREATE TABLE IF NOT EXISTS harness_runs (
    id                TEXT    PRIMARY KEY,
    owner_id          TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    agent_id          TEXT    NOT NULL REFERENCES harness_agents(id) ON DELETE CASCADE,
    session_id        TEXT    NOT NULL REFERENCES harness_sessions(id) ON DELETE CASCADE,
    room_id           TEXT    REFERENCES rooms(id) ON DELETE CASCADE,
    parent_message_id TEXT    REFERENCES messages(id) ON DELETE SET NULL,
    caller_id         TEXT    REFERENCES participants(id) ON DELETE SET NULL,
    state             TEXT    NOT NULL CHECK (state IN (
                        'QUEUED', 'RUNNING', 'AWAITING_APPROVAL', 'COMPLETED',
                        'FAILED', 'CANCELLED', 'RECOVERY_REQUIRED')),
    prompt_text       TEXT    NOT NULL DEFAULT '',
    result_text       TEXT    NOT NULL DEFAULT '',
    error_json        TEXT    CHECK (error_json IS NULL OR json_valid(error_json)),
    trace_id          TEXT    NOT NULL,
    created_at_ms     INTEGER NOT NULL,
    updated_at_ms     INTEGER NOT NULL,
    finished_at_ms    INTEGER
) STRICT;

-- One scope holds one binding per agent. A room scope is keyed by the room id,
-- a standalone scope by the empty string.
CREATE UNIQUE INDEX IF NOT EXISTS idx_harness_sessions_scope
    ON harness_sessions (owner_id, agent_id, scope, IFNULL(room_id, ''));

-- Runs are listed newest first per agent and per room.
CREATE INDEX IF NOT EXISTS idx_harness_runs_agent
    ON harness_runs (agent_id, created_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_harness_runs_room
    ON harness_runs (room_id, created_at_ms DESC)
    WHERE room_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_harness_runs_state
    ON harness_runs (state)
    WHERE state IN ('QUEUED', 'RUNNING', 'AWAITING_APPROVAL');

-- A tool call the engine asked permission for. The room-scoped `tool_calls`
-- table requires a room and a message, which a standalone Harness run does
-- not have, so engine approvals are owner-scoped and carry the run they
-- belong to.
--
-- `args_bound` records whether the exact call arguments were supplied with
-- the request. The engine's public wire carries a tool name and a free-text
-- reason, not the arguments, so a request that arrives unbound has an
-- argument hash over an empty argument set and is not a hash-bound approval.
CREATE TABLE IF NOT EXISTS harness_tool_calls (
    id                TEXT    PRIMARY KEY,
    run_id            TEXT    REFERENCES harness_runs(id) ON DELETE CASCADE,
    call_id           TEXT,
    tool_name         TEXT    NOT NULL,
    risk_tier         TEXT    NOT NULL CHECK (
                        risk_tier IN ('TIER_0_READ_SAFE', 'TIER_1_MUTATING', 'TIER_2_PRIVILEGED')),
    state             TEXT    NOT NULL CHECK (state IN (
                        'REQUESTED', 'VALIDATED', 'AWAITING_HUMAN_APPROVAL', 'RUNNING',
                        'COMPLETED', 'FAILED', 'DENIED', 'TIMED_OUT', 'CANCELLED')),
    args_json         TEXT    NOT NULL CHECK (json_valid(args_json)),
    args_sha256       TEXT    NOT NULL,
    args_bound        INTEGER NOT NULL DEFAULT 0 CHECK (args_bound IN (0, 1)),
    reason            TEXT,
    requested_at_ms   INTEGER NOT NULL,
    decided_at_ms     INTEGER
) STRICT;

-- The human decision on one engine tool call.
CREATE TABLE IF NOT EXISTS harness_tool_approvals (
    id                TEXT    PRIMARY KEY,
    tool_call_id      TEXT    NOT NULL REFERENCES harness_tool_calls(id) ON DELETE CASCADE,
    args_sha256       TEXT    NOT NULL,
    approver_id       TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
    decision          TEXT    NOT NULL CHECK (decision IN ('APPROVED', 'DENIED', 'APPROVED_SESSION')),
    reason            TEXT,
    decided_at_ms     INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_harness_tool_calls_run
    ON harness_tool_calls (run_id, requested_at_ms);

CREATE INDEX IF NOT EXISTS idx_harness_tool_calls_pending
    ON harness_tool_calls (state)
    WHERE state = 'AWAITING_HUMAN_APPROVAL';
