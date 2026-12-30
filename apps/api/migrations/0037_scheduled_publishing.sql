BEGIN;

ALTER TABLE videos
    ADD COLUMN IF NOT EXISTS scheduled_publish_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS scheduled_visibility TEXT;

ALTER TABLE videos
    DROP CONSTRAINT IF EXISTS videos_scheduled_visibility_check;

ALTER TABLE videos
    ADD CONSTRAINT videos_scheduled_visibility_check
    CHECK (
        scheduled_visibility IS NULL
        OR scheduled_visibility IN ('public', 'unlisted')
    );

CREATE INDEX IF NOT EXISTS videos_scheduled_publish_idx
    ON videos (scheduled_publish_at, id)
    WHERE scheduled_publish_at IS NOT NULL
      AND scheduled_visibility IS NOT NULL;

CREATE INDEX IF NOT EXISTS music_releases_scheduled_publish_idx
    ON music_releases (scheduled_at, id)
    WHERE status = 'processing'
      AND scheduled_at IS NOT NULL;

COMMIT;
