BEGIN;

ALTER TABLE live_viewer_sessions
    ALTER COLUMN user_id DROP NOT NULL;

COMMIT;
