BEGIN;

ALTER TABLE posts
    ADD COLUMN IF NOT EXISTS quoted_post_id BIGINT
    REFERENCES posts(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS posts_quoted_post_id_idx
    ON posts (quoted_post_id)
    WHERE quoted_post_id IS NOT NULL;

COMMIT;
