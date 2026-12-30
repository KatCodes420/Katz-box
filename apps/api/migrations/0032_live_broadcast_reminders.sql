BEGIN;

ALTER TABLE notifications
    ADD COLUMN IF NOT EXISTS live_broadcast_id BIGINT
        REFERENCES live_broadcasts(id) ON DELETE CASCADE;

ALTER TABLE notifications
    DROP CONSTRAINT IF EXISTS notifications_kind_check;

ALTER TABLE notifications
    ADD CONSTRAINT notifications_kind_check
    CHECK (kind IN (
        'follow', 'like', 'repost', 'comment', 'reply', 'quote',
        'live_reminder', 'live_now'
    ));

CREATE TABLE IF NOT EXISTS live_broadcast_reminders (
    broadcast_id BIGINT NOT NULL
        REFERENCES live_broadcasts(id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    reminder_sent_at TIMESTAMPTZ,
    live_notified_at TIMESTAMPTZ,
    PRIMARY KEY (broadcast_id, user_id)
);

CREATE INDEX IF NOT EXISTS live_broadcast_reminders_due_idx
    ON live_broadcast_reminders (broadcast_id, reminder_sent_at);

CREATE INDEX IF NOT EXISTS live_broadcast_reminders_live_due_idx
    ON live_broadcast_reminders (broadcast_id, live_notified_at);

CREATE INDEX IF NOT EXISTS notifications_live_broadcast_idx
    ON notifications (recipient_id, live_broadcast_id)
    WHERE live_broadcast_id IS NOT NULL;

GRANT SELECT, INSERT, UPDATE, DELETE
    ON live_broadcast_reminders TO katzbox;

GRANT SELECT, INSERT, UPDATE, DELETE
    ON notifications TO katzbox;

COMMIT;
