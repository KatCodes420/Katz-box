BEGIN;

ALTER TABLE live_broadcasts
    ADD COLUMN IF NOT EXISTS chat_slow_mode_seconds INTEGER
    NOT NULL DEFAULT 0
    CHECK (chat_slow_mode_seconds IN (0, 3, 5, 10, 30, 60));

CREATE TABLE IF NOT EXISTS live_chat_cooldowns (
    broadcast_id BIGINT NOT NULL
        REFERENCES live_broadcasts(id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    last_message_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (broadcast_id, user_id)
);

GRANT SELECT, INSERT, UPDATE, DELETE
    ON live_chat_cooldowns TO katzbox;

COMMIT;
