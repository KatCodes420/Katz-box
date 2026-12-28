BEGIN;

INSERT INTO music_genres (name, slug) VALUES
    ('Alternative', 'alternative'),
    ('Ambient', 'ambient'),
    ('Blues', 'blues'),
    ('Classical', 'classical'),
    ('Country', 'country'),
    ('Dance', 'dance'),
    ('Electronic', 'electronic'),
    ('Folk', 'folk'),
    ('Hip-Hop', 'hip-hop'),
    ('House', 'house'),
    ('Indie', 'indie'),
    ('Jazz', 'jazz'),
    ('Metal', 'metal'),
    ('Pop', 'pop'),
    ('Punk', 'punk'),
    ('R&B', 'r-and-b'),
    ('Reggae', 'reggae'),
    ('Rock', 'rock'),
    ('Soul', 'soul'),
    ('Soundtrack', 'soundtrack'),
    ('Techno', 'techno'),
    ('Trance', 'trance'),
    ('World', 'world'),
    ('Experimental', 'experimental'),
    ('Gospel', 'gospel'),
    ('Latin', 'latin'),
    ('Lo-fi', 'lo-fi'),
    ('Disco', 'disco'),
    ('Drum and Bass', 'drum-and-bass'),
    ('Afrobeats', 'afrobeats'),
    ('Funk', 'funk'),
    ('House', 'house-music')
ON CONFLICT DO NOTHING;

COMMIT;
