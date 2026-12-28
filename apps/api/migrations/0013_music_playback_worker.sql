ALTER TABLE music_tracks
    ADD COLUMN IF NOT EXISTS playback_opus_storage_key TEXT,
    ADD COLUMN IF NOT EXISTS processing_claimed_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS processing_claim_token TEXT;

CREATE INDEX IF NOT EXISTS music_tracks_processing_queue_idx
    ON music_tracks (created_at, id)
    WHERE status = 'processing';
