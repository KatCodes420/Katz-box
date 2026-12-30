BEGIN;

CREATE TABLE IF NOT EXISTS live_creator_watch_qualifications (
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    creator_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    broadcast_id BIGINT NOT NULL REFERENCES live_broadcasts(id) ON DELETE CASCADE,
    qualified_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, broadcast_id)
);

CREATE INDEX IF NOT EXISTS live_creator_watch_qualifications_idx
    ON live_creator_watch_qualifications
       (user_id, creator_id, qualified_at DESC);

CREATE TABLE IF NOT EXISTS live_creator_watch_streaks (
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    creator_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    current_streak INTEGER NOT NULL DEFAULT 1 CHECK (current_streak > 0),
    best_streak INTEGER NOT NULL DEFAULT 1 CHECK (best_streak >= current_streak),
    last_qualified_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, creator_id)
);

GRANT SELECT, INSERT, UPDATE, DELETE
    ON live_creator_watch_qualifications, live_creator_watch_streaks
    TO katzbox;

COMMIT;
