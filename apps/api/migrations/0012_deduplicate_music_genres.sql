BEGIN;

INSERT INTO music_release_genres (release_id, genre_id)
SELECT release_id, 10
FROM music_release_genres
WHERE genre_id = 32
ON CONFLICT DO NOTHING;

INSERT INTO music_track_genres (track_id, genre_id)
SELECT track_id, 10
FROM music_track_genres
WHERE genre_id = 32
ON CONFLICT DO NOTHING;

DELETE FROM music_release_genres WHERE genre_id = 32;
DELETE FROM music_track_genres WHERE genre_id = 32;
DELETE FROM music_genres WHERE slug = 'house-music';

COMMIT;
