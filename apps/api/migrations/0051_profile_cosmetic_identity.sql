CREATE VIEW profile_cosmetic_public_identity AS
SELECT
    u.id AS user_id,
    MAX(c.style_key) FILTER (
        WHERE e.slot = 'avatar_frame'
    ) AS avatar_frame_style,
    MAX(c.style_key) FILTER (
        WHERE e.slot = 'profile_banner'
    ) AS profile_banner_style,
    MAX(c.name) FILTER (
        WHERE e.slot = 'nameplate'
    ) AS nameplate_name,
    MAX(c.style_key) FILTER (
        WHERE e.slot = 'nameplate'
    ) AS nameplate_style,
    COALESCE(
        string_agg(c.icon, '' ORDER BY e.slot)
            FILTER (WHERE e.slot LIKE 'profile_badge_%'),
        ''
    ) AS profile_badge_icons
FROM users u
LEFT JOIN profile_cosmetic_equipment e ON e.user_id = u.id
LEFT JOIN profile_cosmetics c ON c.id = e.cosmetic_id
GROUP BY u.id;

GRANT SELECT ON profile_cosmetic_public_identity TO katzbox;
