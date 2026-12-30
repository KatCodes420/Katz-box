BEGIN;

CREATE TABLE IF NOT EXISTS live_polls (
    id BIGSERIAL PRIMARY KEY,
    broadcast_id BIGINT NOT NULL
        REFERENCES live_broadcasts(id) ON DELETE CASCADE,
    created_by BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    question TEXT NOT NULL
        CHECK (char_length(btrim(question)) BETWEEN 1 AND 200),
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'closed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    closed_at TIMESTAMPTZ,
    CHECK (
        (status = 'active' AND closed_at IS NULL)
        OR (status = 'closed' AND closed_at IS NOT NULL)
    )
);

CREATE UNIQUE INDEX IF NOT EXISTS live_polls_one_active_per_broadcast_idx
    ON live_polls (broadcast_id)
    WHERE status = 'active';

CREATE INDEX IF NOT EXISTS live_polls_broadcast_history_idx
    ON live_polls (broadcast_id, created_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS live_poll_options (
    id BIGSERIAL PRIMARY KEY,
    poll_id BIGINT NOT NULL
        REFERENCES live_polls(id) ON DELETE CASCADE,
    option_text TEXT NOT NULL
        CHECK (char_length(btrim(option_text)) BETWEEN 1 AND 100),
    position SMALLINT NOT NULL CHECK (position BETWEEN 1 AND 6),
    UNIQUE (poll_id, position),
    UNIQUE (poll_id, id)
);

CREATE TABLE IF NOT EXISTS live_poll_votes (
    poll_id BIGINT NOT NULL,
    option_id BIGINT NOT NULL,
    user_id BIGINT NOT NULL
        REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (poll_id, user_id),
    FOREIGN KEY (poll_id, option_id)
        REFERENCES live_poll_options(poll_id, id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS live_poll_votes_results_idx
    ON live_poll_votes (poll_id, option_id);

GRANT SELECT, INSERT, UPDATE ON live_polls TO katzbox;
GRANT SELECT, INSERT ON live_poll_options, live_poll_votes TO katzbox;
GRANT USAGE, SELECT ON SEQUENCE
    live_polls_id_seq, live_poll_options_id_seq TO katzbox;

COMMIT;
