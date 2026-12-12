CREATE TABLE collaboration_bridge_sessions (
 room_id TEXT NOT NULL REFERENCES rooms(id),
 participant_id TEXT NOT NULL REFERENCES participants(id),
 token_hash TEXT NOT NULL UNIQUE,
 expires_at_ms INTEGER NOT NULL,
 revoked INTEGER NOT NULL DEFAULT 0 CHECK(revoked IN (0,1)),
 last_seen_at_ms INTEGER,
 runtime_status TEXT NOT NULL DEFAULT 'offline',
 PRIMARY KEY(room_id,participant_id)
) STRICT;

CREATE TABLE agent_conversations (
 room_id TEXT NOT NULL,
 participant_id TEXT NOT NULL,
 provider TEXT NOT NULL,
 mode TEXT NOT NULL CHECK(mode IN ('attached','managed')),
 workspace TEXT NOT NULL,
 conversation_id TEXT,
 PRIMARY KEY(room_id,participant_id),
 UNIQUE(provider,conversation_id),
 FOREIGN KEY(room_id,participant_id) REFERENCES collaboration_bridge_sessions(room_id,participant_id)
) STRICT;

CREATE TABLE agent_executions (
 id TEXT PRIMARY KEY,
 message_id TEXT NOT NULL,
 participant_id TEXT NOT NULL,
 requested_mode TEXT NOT NULL CHECK(requested_mode IN ('attached','managed')),
 actual_mode TEXT CHECK(actual_mode IN ('attached','managed')),
 conversation_id TEXT,
 state TEXT NOT NULL CHECK(state IN ('claimed','activating','running','generating','awaiting_approval','cancelling','ambiguous','completed','failed','cancelled')),
 attempt INTEGER NOT NULL DEFAULT 1,
 error_code TEXT,
 updated_at_ms INTEGER NOT NULL,
 UNIQUE(message_id,participant_id),
 FOREIGN KEY(message_id,participant_id) REFERENCES collaboration_deliveries(message_id,recipient_id)
) STRICT;

CREATE INDEX idx_agent_execution_participant ON agent_executions(participant_id,state);
