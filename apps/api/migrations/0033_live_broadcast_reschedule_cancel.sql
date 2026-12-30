BEGIN;

ALTER TABLE live_broadcasts
    DROP CONSTRAINT IF EXISTS live_broadcasts_status_check;

ALTER TABLE live_broadcasts
    ADD CONSTRAINT live_broadcasts_status_check
    CHECK (status IN (
        'created', 'scheduled', 'live', 'ended', 'cancelled'
    ));

ALTER TABLE notifications
    DROP CONSTRAINT IF EXISTS notifications_kind_check;

ALTER TABLE notifications
    ADD CONSTRAINT notifications_kind_check
    CHECK (kind IN (
        'follow', 'like', 'repost', 'comment', 'reply', 'quote',
        'live_reminder', 'live_now',
        'live_rescheduled', 'live_cancelled'
    ));

COMMIT;
