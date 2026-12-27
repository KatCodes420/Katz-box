-- PostgreSQL 16+ starter schema. Apply via a migration system in production.
CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE actors (
  did TEXT PRIMARY KEY, handle TEXT UNIQUE NOT NULL, display_name TEXT NOT NULL,
  public_key BYTEA NOT NULL, home_server TEXT, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE creator_payment_destinations (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), actor_did TEXT NOT NULL REFERENCES actors(did),
  scheme TEXT NOT NULL, destination TEXT NOT NULL, chain TEXT, verified_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(), UNIQUE(actor_did, scheme, destination)
);
CREATE TABLE follows (
  follower_did TEXT REFERENCES actors(did), followed_did TEXT REFERENCES actors(did),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(), PRIMARY KEY(follower_did, followed_did)
);
CREATE TABLE posts (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), actor_did TEXT NOT NULL REFERENCES actors(did),
  body TEXT NOT NULL DEFAULT '', edited_at TIMESTAMPTZ, visibility TEXT NOT NULL DEFAULT 'public',
  language TEXT, is_ai_generated BOOLEAN NOT NULL DEFAULT false,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(), deleted_at TIMESTAMPTZ
);
CREATE TABLE post_media (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), post_id UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
  object_key TEXT NOT NULL, media_type TEXT NOT NULL, alt_text TEXT, position INT NOT NULL DEFAULT 0
);
CREATE TABLE stories (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), actor_did TEXT NOT NULL REFERENCES actors(did),
  object_key TEXT NOT NULL, expires_at TIMESTAMPTZ NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE comments (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), post_id UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
  parent_id UUID REFERENCES comments(id) ON DELETE CASCADE, actor_did TEXT NOT NULL REFERENCES actors(did),
  body TEXT NOT NULL, score INT NOT NULL DEFAULT 0, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX comments_post_parent_idx ON comments(post_id, parent_id, created_at DESC);
CREATE TABLE community_notes (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), post_id UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
  author_did TEXT NOT NULL REFERENCES actors(did), body TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'proposed',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE note_votes (
  note_id UUID REFERENCES community_notes(id) ON DELETE CASCADE, voter_did TEXT REFERENCES actors(did),
  helpful BOOLEAN NOT NULL, PRIMARY KEY(note_id, voter_did)
);
CREATE TABLE custom_feeds (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), owner_did TEXT NOT NULL REFERENCES actors(did),
  name TEXT NOT NULL, rules JSONB NOT NULL DEFAULT '{}', is_public BOOLEAN NOT NULL DEFAULT false
);
CREATE TABLE videos (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), post_id UUID REFERENCES posts(id),
  title TEXT NOT NULL, description TEXT, playback_manifest TEXT NOT NULL, duration_seconds INT NOT NULL,
  aspect_ratio TEXT NOT NULL DEFAULT '16:9'
);
CREATE TABLE video_chapters (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), video_id UUID NOT NULL REFERENCES videos(id) ON DELETE CASCADE,
  title TEXT NOT NULL, start_seconds INT NOT NULL, position INT NOT NULL
);
CREATE TABLE servers (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), origin TEXT UNIQUE NOT NULL, name TEXT NOT NULL,
  description TEXT, federation_enabled BOOLEAN NOT NULL DEFAULT false
);
CREATE TABLE server_members (
  server_id UUID REFERENCES servers(id) ON DELETE CASCADE, actor_did TEXT REFERENCES actors(did),
  role TEXT NOT NULL DEFAULT 'member', joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY(server_id, actor_did)
);
CREATE TABLE channels (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), server_id UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
  name TEXT NOT NULL, kind TEXT NOT NULL CHECK (kind IN ('text','forum','voice')),
  category TEXT, is_publicly_indexed BOOLEAN NOT NULL DEFAULT false
);
CREATE TABLE boards (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), owner_did TEXT NOT NULL REFERENCES actors(did),
  name TEXT NOT NULL, description TEXT, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE board_items (
  board_id UUID REFERENCES boards(id) ON DELETE CASCADE, post_id UUID REFERENCES posts(id) ON DELETE CASCADE,
  saved_at TIMESTAMPTZ NOT NULL DEFAULT now(), PRIMARY KEY(board_id, post_id)
);
CREATE TABLE conversations (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), is_group BOOLEAN NOT NULL DEFAULT false,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE conversation_members (
  conversation_id UUID REFERENCES conversations(id) ON DELETE CASCADE,
  actor_did TEXT REFERENCES actors(did), PRIMARY KEY(conversation_id, actor_did)
);
CREATE TABLE messages (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(), conversation_id UUID NOT NULL REFERENCES conversations(id),
  sender_did TEXT NOT NULL REFERENCES actors(did), ciphertext BYTEA NOT NULL,
  client_message_id UUID NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE(sender_did, client_message_id)
);
