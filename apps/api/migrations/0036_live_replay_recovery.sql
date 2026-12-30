BEGIN;

ALTER TABLE videos
    ADD COLUMN IF NOT EXISTS processing_attempts INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS processing_error TEXT;

ALTER TABLE videos
    DROP CONSTRAINT IF EXISTS videos_processing_attempts_check;

ALTER TABLE videos
    ADD CONSTRAINT videos_processing_attempts_check
    CHECK (processing_attempts BETWEEN 0 AND 5);

CREATE INDEX IF NOT EXISTS videos_live_replay_processing_idx
    ON videos (status, processing_claimed_at, created_at)
    WHERE live_broadcast_id IS NOT NULL
      AND status IN ('processing', 'failed');

COMMIT;
