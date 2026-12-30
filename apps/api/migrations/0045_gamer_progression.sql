CREATE TABLE user_game_completions (
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id BIGINT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    completed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, game_id)
);

CREATE INDEX user_game_completions_recent_idx
    ON user_game_completions(user_id, completed_at DESC);

GRANT SELECT, INSERT, DELETE
    ON TABLE user_game_completions TO katzbox;
