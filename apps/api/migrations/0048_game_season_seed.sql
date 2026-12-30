INSERT INTO game_seasons (season_key, name, starts_at, ends_at)
VALUES
('winter-2026-27', 'Winter 2026/27', '2026-12-01 00:00:00+01', '2027-03-01 00:00:00+01'),
('spring-2027',    'Spring 2027',    '2027-03-01 00:00:00+01', '2027-06-01 00:00:00+02'),
('summer-2027',    'Summer 2027',    '2027-06-01 00:00:00+02', '2027-09-01 00:00:00+02'),
('autumn-2027',    'Autumn 2027',    '2027-09-01 00:00:00+02', '2027-12-01 00:00:00+01'),
('winter-2027-28', 'Winter 2027/28', '2027-12-01 00:00:00+01', '2028-03-01 00:00:00+01')
ON CONFLICT (season_key) DO NOTHING;

INSERT INTO game_season_badges
    (season_id, badge_key, title, description, icon, metric,
     threshold_value, reward_points, display_order)
SELECT s.id, b.badge_key, b.title, b.description, b.icon, b.metric,
       b.threshold_value, b.reward_points, b.display_order
FROM game_seasons s
CROSS JOIN (VALUES
    ('first_steps', 'First Steps', 'Play your first different game this season.', '👣', 'unique_games', 1, 10, 1),
    ('explorer', 'Explorer', 'Play three different games this season.', '🧭', 'unique_games', 3, 20, 2),
    ('marathoner', 'Marathoner', 'Accumulate five tracked play hours this season.', '⏱️', 'play_hours', 5, 30, 3),
    ('completionist', 'Completionist', 'Complete one game this season.', '🏁', 'completed_games', 1, 25, 4),
    ('achievement_hunter', 'Achievement Hunter', 'Earn three achievements this season.', '🏆', 'achievements', 3, 20, 5),
    ('collector', 'Collector', 'Acquire three eligible games this season.', '🎮', 'owned_games', 3, 20, 6)
) AS b(badge_key, title, description, icon, metric, threshold_value, reward_points, display_order)
WHERE s.season_key IN (
    'winter-2026-27', 'spring-2027', 'summer-2027',
    'autumn-2027', 'winter-2027-28'
)
ON CONFLICT (season_id, badge_key) DO NOTHING;
