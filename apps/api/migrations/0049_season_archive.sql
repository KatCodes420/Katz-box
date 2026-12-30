ALTER TABLE game_seasons
    ADD COLUMN finalized_at TIMESTAMPTZ;

CREATE TABLE game_season_leaderboard_snapshots (
    season_id BIGINT NOT NULL
        REFERENCES game_seasons(id) ON DELETE CASCADE,
    user_id BIGINT
        REFERENCES users(id) ON DELETE SET NULL,
    rank BIGINT NOT NULL CHECK (rank > 0),
    username_snapshot TEXT NOT NULL,
    display_name_snapshot TEXT NOT NULL,
    unique_games BIGINT NOT NULL DEFAULT 0,
    played_hours BIGINT NOT NULL DEFAULT 0,
    completed_games BIGINT NOT NULL DEFAULT 0,
    achievements_earned BIGINT NOT NULL DEFAULT 0,
    owned_games BIGINT NOT NULL DEFAULT 0,
    badges_earned BIGINT NOT NULL DEFAULT 0,
    badge_points BIGINT NOT NULL DEFAULT 0,
    season_points BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (season_id, rank),
    UNIQUE (season_id, user_id)
);

CREATE INDEX game_season_snapshots_user_idx
    ON game_season_leaderboard_snapshots(user_id, season_id);

GRANT SELECT, INSERT ON game_season_leaderboard_snapshots TO katzbox;
GRANT SELECT, UPDATE ON game_seasons TO katzbox;
