-- Add a dedicated avatar decoration equipment slot.
ALTER TABLE profile_cosmetics
    DROP CONSTRAINT profile_cosmetics_slot_check;

ALTER TABLE profile_cosmetics
    ADD CONSTRAINT profile_cosmetics_slot_check
    CHECK (slot IN (
        'avatar_frame',
        'avatar_decoration',
        'profile_banner',
        'nameplate',
        'profile_badge'
    ));

ALTER TABLE profile_cosmetic_equipment
    DROP CONSTRAINT profile_cosmetic_equipment_slot_check;

ALTER TABLE profile_cosmetic_equipment
    ADD CONSTRAINT profile_cosmetic_equipment_slot_check
    CHECK (slot IN (
        'avatar_frame',
        'avatar_decoration',
        'profile_banner',
        'nameplate',
        'profile_badge_1',
        'profile_badge_2',
        'profile_badge_3'
    ));

-- Add three new animated profile effects.
ALTER TABLE profile_style_settings
    DROP CONSTRAINT profile_style_settings_profile_effect_check;

ALTER TABLE profile_style_settings
    ADD CONSTRAINT profile_style_settings_profile_effect_check
    CHECK (profile_effect IN (
        'none',
        'aurora',
        'stardust',
        'electric_pulse',
        'floating_stars',
        'falling_petals',
        'drifting_embers'
    ));

-- Original Katz-box avatar decorations.
INSERT INTO profile_cosmetics
    (cosmetic_key, name, description, slot, icon, style_key, rarity)
VALUES
    ('neon-halo-decoration',
     'Neon Halo',
     'A luminous ring that surrounds your avatar.',
     'avatar_decoration', '💫', 'avatar-decoration-neon-halo', 'rare'),

    ('orbiting-rings-decoration',
     'Orbiting Rings',
     'Celestial rings orbiting your avatar.',
     'avatar_decoration', '🪐', 'avatar-decoration-orbiting-rings', 'epic'),

    ('celestial-crown-decoration',
     'Celestial Crown',
     'A radiant crown above your avatar.',
     'avatar_decoration', '👑', 'avatar-decoration-celestial-crown', 'epic'),

    ('pixel-sparks-decoration',
     'Pixel Sparks',
     'Retro pixel sparks around your avatar.',
     'avatar_decoration', '✨', 'avatar-decoration-pixel-sparks', 'rare'),

    ('floral-wreath-decoration',
     'Floral Wreath',
     'A soft floral wreath around your avatar.',
     'avatar_decoration', '🌸', 'avatar-decoration-floral-wreath', 'rare'),

    ('electric-aura-decoration',
     'Electric Aura',
     'A vivid electric aura around your avatar.',
     'avatar_decoration', '⚡', 'avatar-decoration-electric-aura', 'legendary')
ON CONFLICT (cosmetic_key) DO NOTHING;

-- Add the decoration style to the existing public identity view.
-- Existing columns retain their order; the new column is appended.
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
    COALESCE(ss.profile_effect, 'none') AS profile_effect,
    MAX(c.style_key) FILTER (
        WHERE e.slot = 'avatar_decoration'
    ) AS avatar_decoration_style
FROM users u
LEFT JOIN profile_cosmetic_equipment e ON e.user_id = u.id
LEFT JOIN profile_cosmetics c ON c.id = e.cosmetic_id
LEFT JOIN profile_style_settings ss ON ss.user_id = u.id
GROUP BY u.id, ss.user_id;

GRANT SELECT ON profile_cosmetic_public_identity TO katzbox;
