ALTER TABLE local_agent_launches
ADD COLUMN start_after_room_seq INTEGER NOT NULL DEFAULT 0 CHECK(start_after_room_seq>=0);
