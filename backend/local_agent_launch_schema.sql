CREATE TABLE local_agent_launches (
 room_id TEXT NOT NULL,
 participant_id TEXT NOT NULL,
 PRIMARY KEY(room_id,participant_id),
 FOREIGN KEY(room_id,participant_id) REFERENCES collaboration_bridge_sessions(room_id,participant_id)
) STRICT;
