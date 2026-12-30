ALTER TABLE user_game_completions
    ADD COLUMN is_completed BOOLEAN NOT NULL DEFAULT TRUE;

GRANT UPDATE ON TABLE user_game_completions TO katzbox;
