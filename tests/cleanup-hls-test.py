import os
import re
import subprocess
import sys
import urllib.parse
from pathlib import Path

if len(sys.argv) != 2 or not re.fullmatch(r"kbtest[0-9]+", sys.argv[1]):
    raise SystemExit("Refusing cleanup: expected one kbtest<number> username.")

username = sys.argv[1]
config = {}

for line in Path(".env").read_text().splitlines():
    line = line.strip()
    if line and not line.startswith("#") and "=" in line:
        key, value = line.split("=", 1)
        config[key.strip()] = value.strip().strip("'").strip('"')

parsed = urllib.parse.urlsplit(config["DATABASE_URL"])
env = os.environ.copy()
env.update({
    "PGHOST": parsed.hostname or "127.0.0.1",
    "PGPORT": str(parsed.port or 5432),
    "PGUSER": urllib.parse.unquote(parsed.username or ""),
    "PGPASSWORD": urllib.parse.unquote(parsed.password or ""),
    "PGDATABASE": parsed.path.lstrip("/"),
})

quoted = "'" + username + "'"
query = f"""
WITH target_videos AS (
    SELECT id, source_storage_key, playback_storage_key,
           poster_storage_key, hls_master_storage_key
    FROM videos
    WHERE user_id IN (SELECT id FROM users WHERE username={quoted})
),
files AS (
    SELECT source_storage_key AS storage_key FROM target_videos
    UNION ALL SELECT playback_storage_key FROM target_videos
    UNION ALL SELECT poster_storage_key FROM target_videos
    UNION ALL SELECT hls_master_storage_key FROM target_videos
    UNION ALL
    SELECT playlist_storage_key FROM video_renditions
    WHERE video_id IN (SELECT id FROM target_videos)
    UNION ALL
    SELECT playlist_storage_key FROM video_audio_tracks
    WHERE video_id IN (SELECT id FROM target_videos)
),
prefixes AS (
    SELECT segment_prefix FROM video_renditions
    WHERE video_id IN (SELECT id FROM target_videos)
    UNION ALL
    SELECT segment_prefix FROM video_audio_tracks
    WHERE video_id IN (SELECT id FROM target_videos)
)
SELECT 'file', storage_key FROM files WHERE storage_key IS NOT NULL
UNION ALL
SELECT 'prefix', segment_prefix FROM prefixes WHERE segment_prefix IS NOT NULL;
"""

result = subprocess.run(
    ["psql", "-X", "-q", "-A", "-t", "-F", "\t",
     "-v", "ON_ERROR_STOP=1", "-c", query],
    env=env, capture_output=True, text=True
)
if result.returncode:
    print(result.stderr, file=sys.stderr)
    raise SystemExit(result.returncode)

storage_dir = Path(
    os.environ.get("VIDEO_STORAGE_DIR", config.get("VIDEO_STORAGE_DIR", "var/video-private"))
).resolve()

removed = 0
for line in result.stdout.splitlines():
    parts = line.split("\t", 1)
    if len(parts) != 2:
        continue

    kind, key = parts
    if not re.fullmatch(r"[A-Za-z0-9_.-]{1,160}", key):
        print(f"Skipped unsafe storage key: {key!r}", file=sys.stderr)
        continue

    if key in {".", ".."}:
        continue

    if kind == "file":
        path = storage_dir / key
        if path.is_file():
            path.unlink()
            removed += 1
    elif kind == "prefix" and re.fullmatch(r"[A-Za-z0-9_-]{1,120}", key):
        for path in storage_dir.iterdir():
            if path.is_file() and path.name.startswith(key + "_"):
                path.unlink()
                removed += 1

delete = subprocess.run(
    ["psql", "-X", "-q", "-v", "ON_ERROR_STOP=1", "-c",
     f"DELETE FROM users WHERE username={quoted};"],
    env=env, capture_output=True, text=True
)
if delete.returncode:
    print(delete.stderr, file=sys.stderr)
    raise SystemExit(delete.returncode)

print(f"HLS test cleanup complete. Removed {removed} media files and the temporary account.")
