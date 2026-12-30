BEGIN;

CREATE TABLE IF NOT EXISTS notification_preferences (
    user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    social_follow BOOLEAN NOT NULL DEFAULT TRUE,
    social_like BOOLEAN NOT NULL DEFAULT TRUE,
    social_repost BOOLEAN NOT NULL DEFAULT TRUE,
    social_comment BOOLEAN NOT NULL DEFAULT TRUE,
    social_reply BOOLEAN NOT NULL DEFAULT TRUE,
    social_quote BOOLEAN NOT NULL DEFAULT TRUE,
    live_reminder BOOLEAN NOT NULL DEFAULT TRUE,
    live_now BOOLEAN NOT NULL DEFAULT TRUE,
    live_rescheduled BOOLEAN NOT NULL DEFAULT TRUE,
    live_cancelled BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE OR REPLACE FUNCTION filter_disabled_notification()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
DECLARE
    enabled BOOLEAN;
BEGIN
    SELECT CASE NEW.kind
        WHEN 'follow' THEN social_follow
        WHEN 'like' THEN social_like
        WHEN 'repost' THEN social_repost
        WHEN 'comment' THEN social_comment
        WHEN 'reply' THEN social_reply
        WHEN 'quote' THEN social_quote
        WHEN 'live_reminder' THEN live_reminder
        WHEN 'live_now' THEN live_now
        WHEN 'live_rescheduled' THEN live_rescheduled
        WHEN 'live_cancelled' THEN live_cancelled
        ELSE TRUE
    END
    INTO enabled
    FROM notification_preferences
    WHERE user_id = NEW.recipient_id;

    IF FOUND AND NOT enabled THEN
        RETURN NULL;
    END IF;

    RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS notifications_preference_filter ON notifications;

CREATE TRIGGER notifications_preference_filter
BEFORE INSERT ON notifications
FOR EACH ROW
EXECUTE FUNCTION filter_disabled_notification();

GRANT SELECT, INSERT, UPDATE ON notification_preferences TO katzbox;

COMMIT;
