import getpass
import json
import os
import re
import shutil
import stat
import subprocess
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
import zlib
import struct
from datetime import datetime, timedelta, timezone
from pathlib import Path

from test_account_cleanup import TestAccountCleanup

test_cleanup = TestAccountCleanup()

BASE = "http://127.0.0.1:3000"
MAILBOX = Path(".local-mail")
ROOT = Path.cwd()

PASSWORD = None
ARTIST_USERNAME = None
ARTIST_TOKEN = None

STORAGE_KEY = re.compile(
    r"(?:playback-)?[A-Za-z0-9_-]{43}\."
    r"(?:flac|wav|mp3|aac|ogg|jpg|jpeg|png|webp|m4a)"
)


def request(path, method="GET", body=None, token=None, raw=None,
            content_type=None, expect_binary=False, extra_headers=None):
    headers = {"Accept": "application/json"}
    data = None

    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode()
    elif raw is not None:
        headers["Content-Type"] = content_type
        data = raw

    if token:
        headers["Authorization"] = "Bearer " + token
    if extra_headers:
        headers.update(extra_headers)

    req = urllib.request.Request(
        BASE + path, data=data, headers=headers, method=method
    )

    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            payload = response.read()
            if expect_binary:
                return response.status, {
                    "body": payload,
                    "headers": {key.title(): value for key, value in response.headers.items()},
                }
            return response.status, json.loads(payload) if payload else None
    except urllib.error.HTTPError as error:
        payload = error.read()
        try:
            result = json.loads(payload) if payload else None
        except json.JSONDecodeError:
            result = payload if expect_binary else None
        return error.code, result


def require_status(label, actual, expected, result=None):
    if actual != expected:
        raise RuntimeError(
            f"{label}: expected HTTP {expected}, got HTTP {actual}: {result}"
        )
    return result


def register_and_login(label):
    username = "musicqa_" + uuid.uuid4().hex[:8]
    test_cleanup.add(username)
    email = username + "@example.test"

    MAILBOX.unlink(missing_ok=True)
    status, result = request("/v1/auth/register", "POST", {
        "username": username,
        "email": email,
        "password": PASSWORD,
    })
    require_status(f"{label} registration", status, 202, result)

    for _ in range(100):
        if MAILBOX.exists() and MAILBOX.stat().st_size:
            break
        time.sleep(0.1)
    else:
        raise RuntimeError(f"{label}: verification email not found.")

    link = MAILBOX.read_text().strip()
    verify_token = urllib.parse.parse_qs(
        urllib.parse.urlparse(link).query
    ).get("verify", [None])[0]
    if not verify_token:
        raise RuntimeError(f"{label}: invalid verification link.")

    status, result = request(
        "/v1/auth/verify-email", "POST", {"token": verify_token}
    )
    require_status(f"{label} email verification", status, 200, result)

    status, result = request("/v1/auth/login", "POST", {
        "email": email,
        "password": PASSWORD,
    })
    require_status(f"{label} login", status, 200, result)

    token = result.get("token") if result else None
    if not token:
        raise RuntimeError(f"{label}: login returned no session token.")

    print(f"PASS: {label} account registered, verified and signed in.")
    return token, username


def multipart(fields, filename, content_type, file_data):
    boundary = "----KatzBoxMusic" + uuid.uuid4().hex
    chunks = []

    for name, value in fields:
        chunks.extend([
            f"--{boundary}\r\n".encode(),
            f'Content-Disposition: form-data; name="{name}"\r\n\r\n'.encode(),
            str(value).encode(),
            b"\r\n",
        ])

    chunks.extend([
        f"--{boundary}\r\n".encode(),
        (
            f'Content-Disposition: form-data; name="file"; '
            f'filename="{filename}"\r\n'
        ).encode(),
        f"Content-Type: {content_type}\r\n\r\n".encode(),
        file_data,
        b"\r\n",
        f"--{boundary}--\r\n".encode(),
    ])

    return f"multipart/form-data; boundary={boundary}", b"".join(chunks)


def png_chunk(kind, data):
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    )


def make_png():
    header = struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)
    pixel = zlib.compress(b"\x00\x30\x80\xd0")
    return (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", header)
        + png_chunk(b"IDAT", pixel)
        + png_chunk(b"IEND", b"")
    )


def run_ffmpeg(args):
    result = subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", "-loglevel", "error", "-y"]
        + args,
        capture_output=True,
        text=True,
    )
    if result.returncode:
        raise RuntimeError("FFmpeg fixture generation failed: " + result.stderr[-1500:])


def make_audio_fixtures():
    temporary = tempfile.TemporaryDirectory(prefix="katz-music-api-")
    directory = Path(temporary.name)
    master = directory / "master.flac"
    demo = directory / "demo.mp3"

    run_ffmpeg([
        "-f", "lavfi",
        "-i", "sine=frequency=440:sample_rate=48000:duration=3",
        "-c:a", "flac",
        str(master),
    ])
    run_ffmpeg([
        "-f", "lavfi",
        "-i", "sine=frequency=660:sample_rate=44100:duration=8",
        "-t", "8",
        "-c:a", "libmp3lame",
        "-b:a", "96k",
        str(demo),
    ])

    if not master.is_file() or master.stat().st_size == 0:
        raise RuntimeError("FLAC fixture is missing or empty.")
    if not demo.is_file() or demo.stat().st_size == 0:
        raise RuntimeError("MP3 demo fixture is missing or empty.")

    return temporary, master.read_bytes(), demo.read_bytes(), make_png()


def worker_is_running():
    for comm in Path("/proc").glob("[0-9]*/comm"):
        try:
            if comm.read_text().strip() == "music-worker":
                return True
        except (OSError, UnicodeDecodeError):
            pass
    return False


def wait_for_track_ready(release_id, track_id, token):
    deadline = time.monotonic() + 180
    last_status = None

    while time.monotonic() < deadline:
        status, result = request(
            f"/v1/music/releases/{release_id}/manage", token=token
        )
        require_status("Read release processing status", status, 200, result)

        track = next(
            (item for item in result.get("tracks", [])
             if item.get("id") == track_id),
            None,
        )
        if track is None:
            raise RuntimeError("Uploaded track disappeared from release.")

        last_status = track.get("status")
        if last_status == "ready":
            print("PASS: Music worker generated AAC and Opus playback assets.")
            return track
        if last_status == "failed":
            break

        time.sleep(1)

    log_path = Path("var/log/music-worker.log")
    detail = ""
    if log_path.exists():
        detail = log_path.read_text(errors="replace")[-2500:]

    raise RuntimeError(
        f"Music worker did not ready track {track_id}; "
        f"last status={last_status}. Worker log tail:\n{detail}"
    )


def database_environment():
    values = {}
    for line in Path(".env").read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#") and "=" in line:
            key, value = line.split("=", 1)
            values[key.strip()] = value.strip().strip("'\"")

    parsed = urllib.parse.urlsplit(values["DATABASE_URL"])
    env = os.environ.copy()
    env.update({
        "PGHOST": parsed.hostname or "127.0.0.1",
        "PGPORT": str(parsed.port or 5432),
        "PGUSER": urllib.parse.unquote(parsed.username or ""),
        "PGPASSWORD": urllib.parse.unquote(parsed.password or ""),
        "PGDATABASE": parsed.path.lstrip("/"),
    })

    query = urllib.parse.parse_qs(parsed.query)
    if "sslmode" in query:
        env["PGSSLMODE"] = query["sslmode"][0]

    storage_value = os.environ.get(
        "MUSIC_STORAGE_DIR",
        values.get("MUSIC_STORAGE_DIR", "var/music-private"),
    )
    storage_dir = Path(storage_value)
    if not storage_dir.is_absolute():
        storage_dir = ROOT / storage_dir

    return env, storage_dir


def cleanup_music_files():
    usernames = sorted(test_cleanup.usernames)
    if not usernames:
        return 0

    if any(not re.fullmatch(r"musicqa_[0-9a-f]{8}", name) for name in usernames):
        raise RuntimeError("Refusing Music cleanup for an unexpected username.")

    env, storage_dir = database_environment()
    quoted = ", ".join(f"'{name}'" for name in usernames)

    sql = f"""
        WITH artist_ids AS (
            SELECT a.user_id
            FROM music_artists a
            JOIN users u ON u.id=a.user_id
            WHERE u.username IN ({quoted})
        ),
        asset_keys AS (
            SELECT r.cover_storage_key AS storage_key
            FROM music_releases r
            WHERE r.artist_id IN (SELECT user_id FROM artist_ids)
            UNION ALL
            SELECT t.source_storage_key
            FROM music_tracks t
            WHERE t.artist_id IN (SELECT user_id FROM artist_ids)
            UNION ALL
            SELECT t.playback_storage_key
            FROM music_tracks t
            WHERE t.artist_id IN (SELECT user_id FROM artist_ids)
            UNION ALL
            SELECT t.playback_opus_storage_key
            FROM music_tracks t
            WHERE t.artist_id IN (SELECT user_id FROM artist_ids)
            UNION ALL
            SELECT d.demo_storage_key
            FROM music_track_demos d
            JOIN music_tracks t ON t.id=d.track_id
            WHERE t.artist_id IN (SELECT user_id FROM artist_ids)
        )
        SELECT storage_key
        FROM asset_keys
        WHERE storage_key IS NOT NULL AND storage_key <> '';
    """

    result = subprocess.run(
        ["psql", "-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-c", sql],
        env=env,
        capture_output=True,
        text=True,
    )
    if result.returncode:
        raise RuntimeError("Could not enumerate Music test files: " + result.stderr.strip())

    directory = storage_dir.resolve()
    removed = 0

    for key in result.stdout.splitlines():
        key = key.strip()
        if not STORAGE_KEY.fullmatch(key):
            raise RuntimeError(f"Refusing unexpected Music storage key: {key!r}")

        path = directory / key
        if path.parent != directory:
            raise RuntimeError("Music cleanup path escaped its storage directory.")

        try:
            info = path.lstat()
        except FileNotFoundError:
            continue

        if not stat.S_ISREG(info.st_mode):
            raise RuntimeError(f"Refusing to remove non-regular Music file: {path}")

        path.unlink()
        removed += 1

    print(f"Music test-file cleanup: removed {removed} generated file(s).")
    return removed


def run_tests():
    global ARTIST_USERNAME, ARTIST_TOKEN

    if not worker_is_running():
        raise RuntimeError(
            "The existing music-worker process is not running. "
            "Do not start a second worker; check var/log/music-worker.log."
        )

    temporary, master, demo, cover = make_audio_fixtures()

    try:
        print("\n1. Creating disposable artist and listener accounts...")
        ARTIST_TOKEN, ARTIST_USERNAME = register_and_login("Artist")
        listener_token, listener_username = register_and_login("Listener")

        print("\n2. Checking artist profile setup...")
        status, _ = request("/v1/music/artist/me", token=ARTIST_TOKEN)
        require_status("Artist profile before setup", status, 404)

        status, _ = request(
            "/v1/music/releases", "POST",
            {
                "title": "Should not exist",
                "release_type": "single",
                "visibility": "private",
            },
            ARTIST_TOKEN,
        )
        require_status("Release without artist profile", status, 409)

        status, _ = request(
            "/v1/music/artist", "POST",
            {"artist_name": ""},
            ARTIST_TOKEN,
        )
        require_status("Reject empty artist name", status, 400)

        artist_name = "Music QA " + uuid.uuid4().hex[:8]
        status, artist = request(
            "/v1/music/artist", "POST",
            {
                "artist_name": artist_name,
                "bio": "Temporary automated Music API integration artist.",
            },
            ARTIST_TOKEN,
        )
        require_status("Create artist profile", status, 200, artist)
        if artist.get("artist_name") != artist_name:
            raise RuntimeError(f"Artist profile returned incorrect data: {artist}")

        status, current_artist = request(
            "/v1/music/artist/me", token=ARTIST_TOKEN
        )
        require_status("Read own artist profile", status, 200, current_artist)

        status, _ = request("/v1/music/artist/me", token=listener_token)
        require_status("Listener without artist profile", status, 404)
        print("PASS: Artist profile creation, validation and retrieval.")

        print("\n3. Creating and managing a draft release...")
        release_metadata = {
            "edition": "Deluxe",
            "catalog_number": "KATZ-QA-001",
            "upc": "123456789012",
            "language_code": "en-US",
            "is_explicit": True,
        }
        release_payload = {
            "title": "Katz Music QA " + uuid.uuid4().hex[:8],
            "description": "Automated artist, upload and playback integration test.",
            "release_type": "single",
            "visibility": "public",
            **release_metadata,
        }

        status, _ = request(
            "/v1/music/releases", "POST",
            {**release_payload, "release_type": "invalid"},
            ARTIST_TOKEN,
        )
        require_status("Reject invalid release type", status, 400)

        status, _ = request(
            "/v1/music/releases", "POST",
            {**release_payload, "upc": "NOT-A-UPC"},
            ARTIST_TOKEN,
        )
        require_status("Reject invalid release UPC/EAN", status, 400)

        status, _ = request(
            "/v1/music/releases", "POST",
            {**release_payload, "language_code": "x"},
            ARTIST_TOKEN,
        )
        require_status("Reject invalid release language", status, 400)

        status, release = request(
            "/v1/music/releases", "POST", release_payload, ARTIST_TOKEN
        )
        require_status("Create draft release", status, 201, release)
        release_id = release.get("id")
        if not isinstance(release_id, int) or release.get("status") != "draft":
            raise RuntimeError(f"Unexpected draft release response: {release}")
        if any(release.get(key) != value for key, value in release_metadata.items()):
            raise RuntimeError(f"Created release metadata is incorrect: {release}")

        status, _ = request(
            f"/v1/music/releases/{release_id}", token=listener_token
        )
        require_status("Listener reads unpublished release", status, 404)

        status, _ = request(
            f"/v1/music/releases/{release_id}/manage", token=listener_token
        )
        require_status("Listener manages another artist's release", status, 404)

        status, release_list = request(
            "/v1/music/releases", token=ARTIST_TOKEN
        )
        require_status("List artist releases", status, 200, release_list)
        if not any(item.get("id") == release_id for item in release_list):
            raise RuntimeError("Draft release was not listed for its artist.")

        updated_metadata = {
            "edition": "Anniversary",
            "catalog_number": "KATZ-QA-002",
            "upc": "12345678901234",
            "language_code": "de-DE",
            "is_explicit": False,
        }
        status, updated = request(
            f"/v1/music/releases/{release_id}", "PUT",
            {
                **release_payload,
                "description": "Updated by the automated integration test.",
                **updated_metadata,
            },
            ARTIST_TOKEN,
        )
        require_status("Update draft release", status, 200, updated)
        release_payload["description"] = "Updated by the automated integration test."
        release_payload.update(updated_metadata)
        release_metadata = updated_metadata
        if any(updated.get(key) != value for key, value in release_metadata.items()):
            raise RuntimeError(f"Updated release metadata is incorrect: {updated}")

        status, managed = request(
            f"/v1/music/releases/{release_id}/manage", token=ARTIST_TOKEN
        )
        require_status("Read owner release metadata", status, 200, managed)
        if any(managed.get(key) != value for key, value in release_metadata.items()):
            raise RuntimeError(f"Owner release metadata is incorrect: {managed}")

        print("PASS: Draft release metadata creation, validation, listing and update.")

        print("\n4. Checking cover upload and private access...")
        cover_type, cover_body = multipart(
            [], "qa-cover.png", "image/png", cover
        )
        status, cover_result = request(
            f"/v1/music/releases/{release_id}/cover",
            "POST",
            token=ARTIST_TOKEN,
            raw=cover_body,
            content_type=cover_type,
        )
        require_status("Upload release cover", status, 200, cover_result)

        status, private_cover = request(
            f"/v1/music/releases/{release_id}/cover",
            token=ARTIST_TOKEN,
            expect_binary=True,
        )
        require_status("Artist reads private draft cover", status, 200, private_cover)
        if private_cover["body"] != cover or private_cover["headers"].get("Content-Type") != "image/png":
            raise RuntimeError("Private release cover bytes or content type are incorrect.")

        status, _ = request(
            f"/v1/music/releases/{release_id}/cover",
            token=listener_token,
        )
        require_status("Listener reads private draft cover", status, 404)

        print("PASS: Cover upload, owner access and private cover protection.")

        print("\n5. Checking genre catalogue and assignments...")
        status, genres = request("/v1/music/genres")
        require_status("List music genres", status, 200, genres)
        rock = next((item for item in genres if item.get("slug") == "rock"), None)
        if not rock:
            raise RuntimeError("Expected seeded Rock genre was not found.")

        genre_ids = [rock["id"]]
        status, result = request(
            f"/v1/music/releases/{release_id}/genres", "PUT",
            {"genre_ids": genre_ids},
            ARTIST_TOKEN,
        )
        require_status("Assign release genre", status, 200, result)

        status, _ = request(
            f"/v1/music/releases/{release_id}/genres", "PUT",
            {"genre_ids": [rock["id"], rock["id"]]},
            ARTIST_TOKEN,
        )
        require_status("Reject duplicate release genres", status, 400)

        print("PASS: Genre catalogue, assignment and duplicate validation.")

        print("\n6. Checking release credits...")
        status, _ = request(
            f"/v1/music/releases/{release_id}/credits", "POST",
            {
                "artist_id": None,
                "credited_name": "QA Guest Producer",
                "role": "Producer",
                "display_order": 1,
            },
            ARTIST_TOKEN,
        )
        require_status("Add release credit", status, 201)

        status, own_release_credits = request(
            f"/v1/music/releases/{release_id}/credits", token=ARTIST_TOKEN
        )
        require_status("Artist lists draft release credits", status, 200, own_release_credits)
        if not any(item.get("credited_name") == "QA Guest Producer"
                   for item in own_release_credits):
            raise RuntimeError("Artist cannot see their draft release credit.")

        status, other_release_credits = request(
            f"/v1/music/releases/{release_id}/credits", token=listener_token
        )
        require_status("Listener cannot see draft release credits", status, 200, other_release_credits)
        if other_release_credits:
            raise RuntimeError("Draft release credits leaked to another user.")

        status, anonymous_release_credits = request(
            f"/v1/music/releases/{release_id}/credits"
        )
        require_status("Anonymous visitor cannot see draft release credits", status, 200, anonymous_release_credits)
        if anonymous_release_credits:
            raise RuntimeError("Draft release credits leaked anonymously.")

        status, _ = request(
            f"/v1/music/releases/{release_id}/credits", "POST",
            {
                "artist_id": None,
                "credited_name": "",
                "role": "Producer",
            },
            ARTIST_TOKEN,
        )
        require_status("Reject empty release credit", status, 400)
        print("PASS: Release credit creation and validation.")

        print("\n7. Uploading and processing a master track...")
        track_fields = [("title", "Katz Music QA Track"), ("track_number", "1")]
        master_type, master_body = multipart(
            track_fields, "qa-master.flac", "audio/flac", master
        )

        status, _ = request(
            f"/v1/music/releases/{release_id}/tracks",
            "POST",
            token=listener_token,
            raw=master_body,
            content_type=master_type,
        )
        require_status("Listener uploads track to artist release", status, 404)

        wrong_type, wrong_body = multipart(
            track_fields, "wrong-master.mp3", "audio/mpeg", demo
        )
        status, _ = request(
            f"/v1/music/releases/{release_id}/tracks",
            "POST",
            token=ARTIST_TOKEN,
            raw=wrong_body,
            content_type=wrong_type,
        )
        require_status("Reject MP3 as master track", status, 400)

        status, track = request(
            f"/v1/music/releases/{release_id}/tracks",
            "POST",
            token=ARTIST_TOKEN,
            raw=master_body,
            content_type=master_type,
        )
        require_status("Upload FLAC master", status, 201, track)
        track_id = track.get("id")
        if (
            not isinstance(track_id, int)
            or track.get("source_format") != "flac"
            or track.get("source_bytes") != len(master)
            or track.get("duration_ms", 0) <= 0
            or track.get("status") != "processing"
        ):
            raise RuntimeError(f"Unexpected master upload response: {track}")
        print("PASS: FLAC validation and master track upload.")

        print("\n8. Checking demo upload validation...")
        invalid_demo_type, invalid_demo_body = multipart(
            [], "invalid.mp3", "audio/mpeg", b"not an audio file"
        )
        status, _ = request(
            f"/v1/music/tracks/{track_id}/demo",
            "POST",
            token=ARTIST_TOKEN,
            raw=invalid_demo_body,
            content_type=invalid_demo_type,
        )
        require_status("Reject invalid demo audio", status, 400)

        status, _ = request(
            f"/v1/music/tracks/{track_id}/demo",
            "POST",
            token=listener_token,
            raw=invalid_demo_body,
            content_type=invalid_demo_type,
        )
        require_status("Listener uploads another artist's demo", status, 404)

        demo_type, demo_body = multipart(
            [], "qa-demo.mp3", "audio/mpeg", demo
        )
        status, demo_result = request(
            f"/v1/music/tracks/{track_id}/demo",
            "POST",
            token=ARTIST_TOKEN,
            raw=demo_body,
            content_type=demo_type,
        )
        require_status("Upload valid MP3 demo", status, 201, demo_result)
        if (
            demo_result.get("demo_format") != "mp3"
            or not 7000 <= demo_result.get("duration_ms", 0) <= 10000
            or demo_result.get("source_bytes") != len(demo)
        ):
            raise RuntimeError(f"Demo metadata is incorrect: {demo_result}")
        print("PASS: Demo format, ownership, file size and duration validation.")

        print("\n9. Adding track genres, credits and timed lyrics...")
        status, result = request(
            f"/v1/music/tracks/{track_id}/genres", "PUT",
            {"genre_ids": genre_ids},
            ARTIST_TOKEN,
        )
        require_status("Assign track genre", status, 200, result)

        status, track_credit = request(
            f"/v1/music/tracks/{track_id}/credits", "POST",
            {
                "artist_id": None,
                "credited_name": "QA Guest Vocalist",
                "role": "Vocalist",
                "display_order": 1,
            },
            ARTIST_TOKEN,
        )
        require_status("Add track credit", status, 201, track_credit)
        track_credit_id = track_credit.get("id")

        status, own_track_credits = request(
            f"/v1/music/tracks/{track_id}/credits", token=ARTIST_TOKEN
        )
        require_status("Artist lists draft track credits", status, 200, own_track_credits)
        if not any(item.get("credited_name") == "QA Guest Vocalist"
                   for item in own_track_credits):
            raise RuntimeError("Artist cannot see their draft track credit.")

        status, other_track_credits = request(
            f"/v1/music/tracks/{track_id}/credits", token=listener_token
        )
        require_status("Listener cannot see draft track credits", status, 200, other_track_credits)
        if other_track_credits:
            raise RuntimeError("Draft track credits leaked to another user.")

        lyrics_payload = {
            "lyrics_text": "A small automated test melody.",
            "status": "draft",
            "lines": [
                {"text": "Opening line", "start_ms": 0, "end_ms": 1000},
                {"text": "Closing line", "start_ms": 1000, "end_ms": 2000},
            ],
        }

        lyrics_path = f"/v1/music/tracks/{track_id}/lyrics/en"

        status, lyrics = request(
            lyrics_path, "PUT", lyrics_payload, ARTIST_TOKEN
        )
        require_status("Save draft lyrics", status, 200, lyrics)
        lyrics_id = lyrics.get("id")
        if lyrics.get("line_count") != 2 or lyrics.get("status") != "draft":
            raise RuntimeError(f"Unexpected draft lyrics response: {lyrics}")

        status, owner_lyrics = request(
            lyrics_path, token=ARTIST_TOKEN
        )
        require_status("Artist reloads private draft lyrics", status, 200, owner_lyrics)
        if owner_lyrics.get("status") != "draft" or len(owner_lyrics.get("lines", [])) != 2:
            raise RuntimeError(f"Artist could not reload draft lyrics: {owner_lyrics}")

        status, _ = request(lyrics_path, token=listener_token)
        require_status("Listener cannot read private draft lyrics", status, 404)

        status, _ = request(lyrics_path)
        require_status("Anonymous visitor cannot read draft lyrics", status, 404)

        lyrics_payload["status"] = "published"
        status, lyrics = request(
            lyrics_path, "PUT", lyrics_payload, ARTIST_TOKEN
        )
        require_status("Publish lyrics document", status, 200, lyrics)
        lyrics_id = lyrics.get("id")
        if lyrics.get("line_count") != 2 or lyrics.get("status") != "published":
            raise RuntimeError(f"Unexpected published lyrics response: {lyrics}")

        status, _ = request(
            f"/v1/music/tracks/{track_id}/lyrics/x", "PUT",
            lyrics_payload, ARTIST_TOKEN,
        )
        require_status("Reject invalid lyrics language", status, 400)

        status, _ = request(lyrics_path)
        require_status("Hide lyrics before release publication", status, 404)

        print("PASS: Track genre, credits, draft privacy and timed lyrics.")

        print("\n10. Waiting for the existing Music worker...")
        ready_track = wait_for_track_ready(release_id, track_id, ARTIST_TOKEN)

        status, managed = request(
            f"/v1/music/releases/{release_id}/manage", token=ARTIST_TOKEN
        )
        require_status("Read release management view", status, 200, managed)
        if (
            managed.get("status") != "draft"
            or managed.get("tracks", [{}])[0].get("status") != "ready"
        ):
            raise RuntimeError(f"Release management state is incorrect: {managed}")

        if "storage_key" in json.dumps(managed) or "playback_storage_key" in json.dumps(managed):
            raise RuntimeError("Private storage keys leaked through release management.")

        print("PASS: Ready track appears in management without storage-key leakage.")

        status, artist_preview = request(
            f"/v1/music/tracks/{track_id}/play-session",
            "POST",
            token=ARTIST_TOKEN,
        )
        require_status("Artist preview does not create analytics session", status, 200, artist_preview)
        if artist_preview.get("tracked") is not False:
            raise RuntimeError(f"Artist preview should not be tracked: {artist_preview}")

        status, _ = request(
            f"/v1/music/tracks/{track_id}/play-session",
            "POST",
            token=listener_token,
        )
        require_status("Listener cannot track private draft playback", status, 404)

        print("PASS: Artist previews excluded and private play sessions protected.")

        print("\n11. Checking private draft streaming and byte ranges...")
        status, private_stream = request(
            f"/v1/music/tracks/{track_id}/stream",
            token=ARTIST_TOKEN,
            expect_binary=True,
        )
        require_status("Artist streams private draft", status, 200, private_stream)
        private_headers = private_stream["headers"]
        if (
            not private_stream["body"]
            or private_headers.get("Content-Type") != "audio/mp4"
            or private_headers.get("Cache-Control") != "private, no-store"
            or private_headers.get("Accept-Ranges") != "bytes"
        ):
            raise RuntimeError(f"Private playback response is incorrect: {private_headers}")

        status, private_range = request(
            f"/v1/music/tracks/{track_id}/stream",
            token=ARTIST_TOKEN,
            expect_binary=True,
            extra_headers={"Range": "bytes=0-63"},
        )
        require_status("Private playback byte range", status, 206, private_range)
        if (
            len(private_range["body"]) != 64
            or not private_range["headers"].get("Content-Range", "").startswith("bytes 0-63/")
        ):
            raise RuntimeError("Private audio byte-range response is incorrect.")

        status, _ = request(
            f"/v1/music/tracks/{track_id}/stream",
            token=listener_token,
        )
        require_status("Listener streams unpublished track", status, 404)
        print("PASS: Private stream ownership and HTTP range handling.")

        print("\n12. Checking schedule, cancellation and publication...")
        future_time = (
            datetime.now(timezone.utc) + timedelta(hours=2)
        ).isoformat()

        status, _ = request(
            f"/v1/music/releases/{release_id}/schedule", "POST",
            {"scheduled_at": "not-a-date"},
            ARTIST_TOKEN,
        )
        require_status("Reject invalid release schedule", status, 400)

        status, scheduled = request(
            f"/v1/music/releases/{release_id}/schedule", "POST",
            {"scheduled_at": future_time},
            ARTIST_TOKEN,
        )
        require_status("Schedule ready release", status, 200, scheduled)
        if scheduled.get("status") != "processing" or not scheduled.get("scheduled_at"):
            raise RuntimeError(f"Release schedule was not saved: {scheduled}")

        status, _ = request(
            f"/v1/music/releases/{release_id}/publish", "POST",
            token=ARTIST_TOKEN,
        )
        require_status("Reject immediate publication of scheduled release", status, 409)

        status, cancelled = request(
            f"/v1/music/releases/{release_id}/schedule",
            "DELETE",
            token=ARTIST_TOKEN,
        )
        require_status("Cancel release schedule", status, 200, cancelled)
        if cancelled.get("status") != "draft" or cancelled.get("scheduled_at") is not None:
            raise RuntimeError(f"Schedule cancellation failed: {cancelled}")

        status, published = request(
            f"/v1/music/releases/{release_id}/publish", "POST",
            token=ARTIST_TOKEN,
        )
        require_status("Publish ready release", status, 200, published)
        if published.get("status") != "published":
            raise RuntimeError(f"Release did not publish: {published}")
        if any(published.get(key) != value for key, value in release_metadata.items()):
            raise RuntimeError(f"Published release metadata is incorrect: {published}")

        print("Checking qualified playback analytics...")
        status, play_session = request(
            f"/v1/music/tracks/{track_id}/play-session",
            "POST",
            token=listener_token,
        )
        require_status("Start listener playback session", status, 201, play_session)

        play_token = play_session.get("token")
        required_listen_ms = play_session.get("required_listen_ms")
        duration_ms = play_session.get("duration_ms")
        if (
            not isinstance(play_token, str)
            or len(play_token) < 32
            or not isinstance(required_listen_ms, int)
            or not isinstance(duration_ms, int)
            or required_listen_ms <= 0
            or required_listen_ms > duration_ms
        ):
            raise RuntimeError(f"Invalid playback session response: {play_session}")

        time.sleep(2.1)
        heartbeat_payload = {
            "token": play_token,
            "position_ms": required_listen_ms,
            "playing": True,
        }
        status, first_play = request(
            "/v1/music/play-sessions/heartbeat",
            "POST",
            heartbeat_payload,
            listener_token,
        )
        require_status("Record first qualified music play", status, 200, first_play)
        if not first_play.get("qualified") or not first_play.get("play_recorded"):
            raise RuntimeError(f"First qualified play was not recorded: {first_play}")

        status, repeated_heartbeat = request(
            "/v1/music/play-sessions/heartbeat",
            "POST",
            heartbeat_payload,
            listener_token,
        )
        require_status("Repeat heartbeat does not duplicate play", status, 200, repeated_heartbeat)
        if repeated_heartbeat.get("play_recorded"):
            raise RuntimeError(f"Repeated heartbeat duplicated a play: {repeated_heartbeat}")

        status, second_session = request(
            f"/v1/music/tracks/{track_id}/play-session",
            "POST",
            token=listener_token,
        )
        require_status("Start second listener session", status, 201, second_session)
        time.sleep(2.1)
        status, repeat_play = request(
            "/v1/music/play-sessions/heartbeat",
            "POST",
            {
                "token": second_session["token"],
                "position_ms": second_session["required_listen_ms"],
                "playing": True,
            },
            listener_token,
        )
        require_status("Suppress repeat track play within 30 minutes", status, 200, repeat_play)
        if not repeat_play.get("qualified") or repeat_play.get("play_recorded"):
            raise RuntimeError(f"Repeat play was not suppressed: {repeat_play}")

        status, analytics = request(
            "/v1/creator/analytics?days=7",
            token=ARTIST_TOKEN,
        )
        require_status("Read creator music play analytics", status, 200, analytics)
        music_analytics = analytics.get("music", {})
        if (
            music_analytics.get("qualified_plays") != 1
            or music_analytics.get("unique_listeners") != 1
            or music_analytics.get("lifetime_qualified_plays") != 1
            or sum(item.get("count", 0) for item in music_analytics.get("daily_plays", [])) != 1
        ):
            raise RuntimeError(f"Qualified music analytics totals are incorrect: {music_analytics}")

        top_track = next(
            (
                item for item in music_analytics.get("top_tracks", [])
                if item.get("id") == track_id
            ),
            None,
        )
        if (
            top_track is None
            or top_track.get("play_count") != 1
            or top_track.get("unique_listeners") != 1
        ):
            raise RuntimeError(f"Top-track analytics are incorrect: {music_analytics}")

        print("PASS: Qualified plays, unique listeners, duplicate suppression and top-track analytics.")

        status, _ = request(
            f"/v1/music/releases/{release_id}", "PUT",
            release_payload,
            ARTIST_TOKEN,
        )
        require_status("Reject editing published release", status, 409)
        print("PASS: Schedule validation, cancellation and publication.")

        print("\n13. Checking public artist, release, cover and lyrics...")
        status, public_release = request(
            f"/v1/music/releases/{release_id}"
        )
        require_status("Read published public release", status, 200, public_release)
        public_tracks = public_release.get("tracks", [])
        if (
            public_release.get("id") != release_id
            or len(public_tracks) != 1
            or public_tracks[0].get("id") != track_id
            or any(public_release.get(key) != value for key, value in release_metadata.items())
        ):
            raise RuntimeError(f"Public release tracklist is incorrect: {public_release}")

        status, public_artist = request(
            f"/v1/music/artists/{ARTIST_USERNAME}"
        )
        require_status("Read public artist profile", status, 200, public_artist)
        artist_release = next(
            (
                item for item in public_artist.get("releases", [])
                if item.get("id") == release_id
            ),
            None,
        )
        if artist_release is None:
            raise RuntimeError("Public artist discography omitted its published release.")
        if any(
            artist_release.get(key) != value
            for key, value in release_metadata.items()
        ):
            raise RuntimeError(
                f"Public artist discography metadata is incorrect: {artist_release}"
            )

        status, public_cover = request(
            f"/v1/music/releases/{release_id}/cover",
            expect_binary=True,
        )
        require_status("Read published public cover", status, 200, public_cover)
        if public_cover["body"] != cover:
            raise RuntimeError("Published cover bytes changed.")

        status, public_lyrics = request(
            f"/v1/music/tracks/{track_id}/lyrics/en"
        )
        require_status("Read published timed lyrics", status, 200, public_lyrics)
        if (
            public_lyrics.get("id") != lyrics_id
            or len(public_lyrics.get("lines", [])) != 2
            or public_lyrics.get("lyrics_text") != lyrics_payload["lyrics_text"]
        ):
            raise RuntimeError(f"Published lyrics are incorrect: {public_lyrics}")

        print("PASS: Public discography, release tracklist, cover and timed lyrics.")

        print("\n14. Checking public streaming and credits...")
        status, public_stream = request(
            f"/v1/music/tracks/{track_id}/stream",
            expect_binary=True,
        )
        require_status("Anonymous streams published track", status, 200, public_stream)
        public_headers = public_stream["headers"]
        if (
            not public_stream["body"]
            or public_headers.get("Content-Type") != "audio/mp4"
            or public_headers.get("Cache-Control") != "public, max-age=3600"
        ):
            raise RuntimeError(f"Public stream response is incorrect: {public_headers}")

        status, public_range = request(
            f"/v1/music/tracks/{track_id}/stream",
            expect_binary=True,
            extra_headers={"Range": "bytes=0-63"},
        )
        require_status("Public playback byte range", status, 206, public_range)
        if len(public_range["body"]) != 64:
            raise RuntimeError("Public audio range returned the wrong number of bytes.")

        status, release_credits = request(
            f"/v1/music/releases/{release_id}/credits"
        )
        require_status("List published release credits", status, 200, release_credits)
        if not any(
            item.get("credited_name") == "QA Guest Producer"
            and item.get("role") == "Producer"
            for item in release_credits
        ):
            raise RuntimeError(f"Release credit was not published: {release_credits}")

        status, track_credits = request(
            f"/v1/music/tracks/{track_id}/credits"
        )
        require_status("List published track credits", status, 200, track_credits)
        if not any(
            item.get("credited_name") == "QA Guest Vocalist"
            and item.get("role") == "Vocalist"
            for item in track_credits
        ):
            raise RuntimeError(f"Track credit was not published: {track_credits}")

        status, _ = request(
            f"/v1/music/credits/{track_credit_id}",
            "DELETE",
            token=listener_token,
        )
        require_status("Listener deletes artist credit", status, 404)

        status, _ = request(
            f"/v1/music/credits/{track_credit_id}",
            "DELETE",
            token=ARTIST_TOKEN,
        )
        require_status("Artist deletes track credit", status, 204)

        status, track_credits = request(
            f"/v1/music/tracks/{track_id}/credits"
        )
        require_status("Verify track credit deletion", status, 200, track_credits)
        if any(item.get("credited_name") == "QA Guest Vocalist" for item in track_credits):
            raise RuntimeError("Deleted track credit remained visible.")

        print("PASS: Public AAC playback, byte ranges and release/track credits.")
        print("PASS: Credit deletion is restricted to the owning artist.")

        print("\nALL MUSIC API INTEGRATION CHECKS PASSED.")

    finally:
        temporary.cleanup()


def main():
    global PASSWORD

    for binary in ("ffmpeg", "ffprobe", "psql"):
        if shutil.which(binary) is None:
            raise RuntimeError(f"Required Music test executable not found: {binary}")

    if not worker_is_running():
        raise RuntimeError(
            "Music worker is not running. Start the existing development stack "
            "before running this suite."
        )

    PASSWORD = getpass.getpass(
        "Temporary test password (12-128 characters): "
    )
    if not 12 <= len(PASSWORD.encode()) <= 128:
        raise RuntimeError("Password must be 12-128 bytes.")

    try:
        run_tests()
    except BaseException:
        try:
            cleanup_music_files()
        except Exception as cleanup_error:
            test_cleanup.usernames.clear()
            print(
                "CLEANUP WARNING: Music files could not be enumerated or removed; "
                "temporary account records were preserved. "
                + str(cleanup_error),
            )
        raise
    else:
        try:
            cleanup_music_files()
        except Exception as cleanup_error:
            test_cleanup.usernames.clear()
            raise RuntimeError(
                "Music file cleanup failed; temporary account records were "
                "preserved for safe manual cleanup: " + str(cleanup_error)
            ) from cleanup_error


if __name__ == "__main__":
    main()
