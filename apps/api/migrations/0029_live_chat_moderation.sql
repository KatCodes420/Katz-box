BEGIN;

ALTER TABLE live_chat_messages
    ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS deleted_by BIGINT
        REFERENCES users(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS deletion_reason TEXT NOT NULL DEFAULT ''
        CHECK (char_length(deletion_reason) <= 300);

CREATE TABLE IF NOT EXISTS live_chat_moderators (
    broadcast_id BIGINT NOT NULL
        REFERENCES live_broadcasts(id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    added_by BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (broadcast_id, user_id)
);

CREATE TABLE IF NOT EXISTS live_chat_restrictions (
    broadcast_id BIGINT NOT NULL
        REFERENCES live_broadcasts(id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    restriction_type TEXT NOT NULL
        CHECK (restriction_type IN ('timeout', 'ban')),
    expires_at TIMESTAMPTZ,
    reason TEXT NOT NULL DEFAULT ''
        CHECK (char_length(reason) <= 300),
    created_by BIGINT
        REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (broadcast_id, user_id),
    CHECK (
        (restriction_type = 'timeout' AND expires_at IS NOT NULL)
        OR
        (restriction_type = 'ban' AND expires_at IS NULL)
    )
);

CREATE INDEX IF NOT EXISTS live_chat_restrictions_active_idx
    ON live_chat_restrictions (broadcast_id, expires_at);

CREATE INDEX IF NOT EXISTS live_chat_messages_visible_history_idx
    ON live_chat_messages (broadcast_id, created_at DESC, id DESC)
    WHERE deleted_at IS NULL;

GRANT SELECT, INSERT, UPDATE, DELETE
    ON live_chat_moderators, live_chat_restrictions
    TO katzbox;

GRANT SELECT, UPDATE
    ON live_chat_messages
    TO katzbox;

COMMIT;
