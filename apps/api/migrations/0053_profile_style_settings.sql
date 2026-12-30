CREATE TABLE profile_style_settings (
    user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,

    display_name_font TEXT NOT NULL DEFAULT 'default'
        CHECK (display_name_font IN (
            'default', 'sleek', 'rounded', 'pixel', 'gothic',
            'handwritten', 'arcade', 'terminal', 'elegant',
            'comic', 'condensed', 'display'
        )),

    display_name_effect TEXT NOT NULL DEFAULT 'solid'
        CHECK (display_name_effect IN (
            'solid', 'gradient', 'neon', 'toon',
            'pop', 'gummy', 'prism'
        )),

    name_color TEXT NOT NULL DEFAULT '#F0F1F4'
        CHECK (name_color ~ '^#[0-9A-Fa-f]{6}$'),

    gradient_start TEXT NOT NULL DEFAULT '#65BAFF'
        CHECK (gradient_start ~ '^#[0-9A-Fa-f]{6}$'),

    gradient_end TEXT NOT NULL DEFAULT '#B9F36B'
        CHECK (gradient_end ~ '^#[0-9A-Fa-f]{6}$'),

    prism_color_1 TEXT NOT NULL DEFAULT '#FF4FD8'
        CHECK (prism_color_1 ~ '^#[0-9A-Fa-f]{6}$'),
    prism_color_2 TEXT NOT NULL DEFAULT '#9B5CFF'
        CHECK (prism_color_2 ~ '^#[0-9A-Fa-f]{6}$'),
    prism_color_3 TEXT NOT NULL DEFAULT '#4DB7FF'
        CHECK (prism_color_3 ~ '^#[0-9A-Fa-f]{6}$'),
    prism_color_4 TEXT NOT NULL DEFAULT '#53E0C1'
        CHECK (prism_color_4 ~ '^#[0-9A-Fa-f]{6}$'),
    prism_color_5 TEXT NOT NULL DEFAULT '#FFE071'
        CHECK (prism_color_5 ~ '^#[0-9A-Fa-f]{6}$'),

    profile_theme TEXT NOT NULL DEFAULT 'dark'
        CHECK (profile_theme IN (
            'dark', 'midnight', 'aurora',
            'sakura', 'ember', 'ocean'
        )),

    profile_effect TEXT NOT NULL DEFAULT 'none'
        CHECK (profile_effect IN (
            'none', 'aurora', 'stardust', 'electric_pulse'
        )),

    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Preserve the existing six cosmetic identity columns.
-- Append style settings for profile and feed consumers.
CREATE OR REPLACE VIEW profile_cosmetic_public_identity AS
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
    ) AS profile_badge_icons,

    COALESCE(ss.display_name_font, 'default') AS display_name_font,
    COALESCE(ss.display_name_effect, 'solid') AS display_name_effect,
    COALESCE(ss.name_color, '#F0F1F4') AS name_color,
    COALESCE(ss.gradient_start, '#65BAFF') AS gradient_start,
    COALESCE(ss.gradient_end, '#B9F36B') AS gradient_end,
    COALESCE(ss.prism_color_1, '#FF4FD8') AS prism_color_1,
    COALESCE(ss.prism_color_2, '#9B5CFF') AS prism_color_2,
    COALESCE(ss.prism_color_3, '#4DB7FF') AS prism_color_3,
    COALESCE(ss.prism_color_4, '#53E0C1') AS prism_color_4,
    COALESCE(ss.prism_color_5, '#FFE071') AS prism_color_5,
    COALESCE(ss.profile_theme, 'dark') AS profile_theme,
    COALESCE(ss.profile_effect, 'none') AS profile_effect

FROM users u
LEFT JOIN profile_cosmetic_equipment e ON e.user_id = u.id
LEFT JOIN profile_cosmetics c ON c.id = e.cosmetic_id
LEFT JOIN profile_style_settings ss ON ss.user_id = u.id
GROUP BY u.id, ss.user_id;

GRANT SELECT, INSERT, UPDATE ON profile_style_settings TO katzbox;
GRANT SELECT ON profile_cosmetic_public_identity TO katzbox;
