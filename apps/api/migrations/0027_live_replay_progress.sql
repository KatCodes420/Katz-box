BEGIN;

CREATE TABLE IF NOT EXISTS live_replay_progress (
    user_id BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    broadcast_id BIGINT NOT NULL
        REFERENCES live_broadcasts(id) ON DELETE CASCADE,
    video_id BIGINT NOT NULL
        REFERENCES videos(id) ON DELETE CASCADE,
    current_time_seconds DOUBLE PRECISION NOT NULL
        CHECK (current_time_seconds >= 0 AND current_time_seconds <= 7200),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, broadcast_id)
);

CREATE INDEX IF NOT EXISTS live_replay_progress_updated_idx
    ON live_replay_progress (updated_at DESC);

GRANT SELECT, INSERT, UPDATE, DELETE
    ON live_replay_progress
    TO katzbox;

COMMIT;
