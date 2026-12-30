BEGIN;

ALTER TABLE live_broadcasts
    ADD COLUMN IF NOT EXISTS category TEXT NOT NULL DEFAULT 'Other';

ALTER TABLE live_broadcasts
    DROP CONSTRAINT IF EXISTS live_broadcasts_category_check;

ALTER TABLE live_broadcasts
    ADD CONSTRAINT live_broadcasts_category_check
    CHECK (category IN (
        'Gaming',
        'Just Chatting',
        'Music',
        'Art',
        'Education',
        'Technology',
        'Sports',
        'IRL',
        'Other'
    ));

CREATE INDEX IF NOT EXISTS live_broadcasts_live_category_idx
    ON live_broadcasts (category, started_at DESC)
    WHERE status = 'live';

COMMIT;
