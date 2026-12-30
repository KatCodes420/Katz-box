BEGIN;

CREATE TABLE IF NOT EXISTS games_wishlists (
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id BIGINT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, game_id)
);

CREATE INDEX IF NOT EXISTS games_wishlists_user_idx
    ON games_wishlists (user_id, created_at DESC);

CREATE INDEX IF NOT EXISTS games_wishlists_game_idx
    ON games_wishlists (game_id);

GRANT SELECT, INSERT, DELETE
    ON games_wishlists TO katzbox;

COMMIT;
