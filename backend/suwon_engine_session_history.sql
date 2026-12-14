-- Keep every session that has run history. Continue selects the newest session
-- in the owner, agent and scope, and starting fresh inserts another binding.
DROP INDEX idx_harness_sessions_scope;

CREATE INDEX idx_harness_sessions_scope
    ON harness_sessions (owner_id, agent_id, scope, IFNULL(room_id, ''), created_at_ms DESC);

CREATE UNIQUE INDEX idx_harness_sessions_engine_identity
    ON harness_sessions (owner_id, agent_id, scope, IFNULL(room_id, ''), engine_session_id);
