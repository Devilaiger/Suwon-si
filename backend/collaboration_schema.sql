CREATE TABLE IF NOT EXISTS collaboration_credentials (
 token_hash TEXT PRIMARY KEY, participant_id TEXT NOT NULL REFERENCES participants(id),
 expires_at_ms INTEGER NOT NULL, revoked INTEGER NOT NULL DEFAULT 0 CHECK(revoked IN (0,1))
) STRICT;
CREATE TABLE IF NOT EXISTS collaboration_deliveries (
 message_id TEXT NOT NULL REFERENCES messages(id), recipient_id TEXT NOT NULL REFERENCES participants(id),
 state TEXT NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','claimed','completed','cancelled')),
 lease_until_ms INTEGER NOT NULL DEFAULT 0, lease_token TEXT, response_id TEXT REFERENCES messages(id),
 PRIMARY KEY(message_id,recipient_id)
) STRICT;
CREATE TABLE IF NOT EXISTS collaboration_invites (
 token_hash TEXT PRIMARY KEY, room_id TEXT NOT NULL REFERENCES rooms(id),
 created_by TEXT NOT NULL REFERENCES participants(id), role TEXT NOT NULL CHECK(role IN ('MEMBER','OBSERVER')),
 principal_type TEXT NOT NULL CHECK(principal_type IN ('HUMAN','EXTERNAL_AGENT')),
 expires_at_ms INTEGER NOT NULL, redeemed_by TEXT REFERENCES participants(id), revoked INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX IF NOT EXISTS idx_collaboration_inbox ON collaboration_deliveries(recipient_id,state);
