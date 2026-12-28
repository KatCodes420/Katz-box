BEGIN;

ALTER TABLE music_videos
    ADD COLUMN IF NOT EXISTS video_id BIGINT
        REFERENCES videos(id) ON DELETE CASCADE;

CREATE UNIQUE INDEX IF NOT EXISTS music_videos_video_id_unique
    ON music_videos(video_id)
    WHERE video_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS music_videos_artist_created_idx
    ON music_videos(artist_id, created_at DESC);

COMMIT;
