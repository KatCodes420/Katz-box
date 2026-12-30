BEGIN;

CREATE INDEX IF NOT EXISTS live_rewards_broadcast_enabled_idx
    ON live_rewards (broadcast_id, enabled, point_cost);

CREATE INDEX IF NOT EXISTS live_reward_redemptions_reward_status_idx
    ON live_reward_redemptions (reward_id, status, created_at DESC);

GRANT SELECT, INSERT, UPDATE, DELETE
    ON live_rewards, live_reward_redemptions
    TO katzbox;

DO $$
DECLARE
    seq_name TEXT;
BEGIN
    seq_name := pg_get_serial_sequence('public.live_rewards', 'id');
    IF seq_name IS NOT NULL THEN
        EXECUTE format(
            'GRANT USAGE, SELECT ON SEQUENCE %s TO katzbox',
            seq_name
        );
    END IF;

    seq_name := pg_get_serial_sequence('public.live_reward_redemptions', 'id');
    IF seq_name IS NOT NULL THEN
        EXECUTE format(
            'GRANT USAGE, SELECT ON SEQUENCE %s TO katzbox',
            seq_name
        );
    END IF;
END $$;

COMMIT;
