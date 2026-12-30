BEGIN;

ALTER TABLE game_builds
    DROP CONSTRAINT IF EXISTS game_builds_platform_check;

ALTER TABLE game_builds
    ADD CONSTRAINT game_builds_platform_check
    CHECK (platform IN ('windows', 'linux', 'macos', 'web', 'android', 'ios'));

ALTER TABLE game_builds
    DROP CONSTRAINT IF EXISTS game_builds_game_id_platform_version_key;

CREATE UNIQUE INDEX IF NOT EXISTS game_builds_platform_version_format_key
    ON game_builds (
        game_id,
        platform,
        version,
        lower(substring(original_filename from '\.([^.]+)$'))
    );

ALTER TABLE game_builds
    DROP CONSTRAINT IF EXISTS game_builds_platform_format_check;

ALTER TABLE game_builds
    ADD CONSTRAINT game_builds_platform_format_check
    CHECK (
        (platform IN ('windows', 'linux', 'macos', 'web')
            AND lower(original_filename) LIKE '%.zip')
        OR
        (platform = 'android'
            AND (lower(original_filename) LIKE '%.apk'
                 OR lower(original_filename) LIKE '%.aab'))
        OR
        (platform = 'ios'
            AND lower(original_filename) LIKE '%.ipa')
    );

COMMIT;
