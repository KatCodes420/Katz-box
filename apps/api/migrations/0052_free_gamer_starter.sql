INSERT INTO profile_cosmetics
    (cosmetic_key, name, description, slot, icon, style_key, rarity)
VALUES
    (
        'gamer-starter-frame',
        'Gamer Starter Frame',
        'A free gaming-themed neon blue avatar frame.',
        'avatar_frame',
        '🎮',
        'avatar-frame-gamer-starter',
        'common'
    )
ON CONFLICT (cosmetic_key) DO NOTHING;
