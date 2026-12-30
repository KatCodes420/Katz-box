import getpass
import hashlib
import io
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
import zipfile
from pathlib import Path

from test_account_cleanup import TestAccountCleanup

test_cleanup = TestAccountCleanup()

BASE = "http://127.0.0.1:3000"
MAILBOX = Path(".local-mail")
CONFIRM_DELETE = "i am sure and want to delete it"

password = getpass.getpass("Temporary test password (12-128 characters): ")
if not 12 <= len(password.encode()) <= 128:
    raise SystemExit("Password must be 12-128 bytes.")


def request(path, method="GET", body=None, token=None, raw=None,
            content_type=None, expect_binary=False):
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

    req = urllib.request.Request(
        BASE + path, data=data, headers=headers, method=method
    )

    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            payload = response.read()
            if expect_binary:
                return response.status, {
                    "body": payload,
                    "headers": dict(response.headers),
                }
            return response.status, json.loads(payload) if payload else None
    except urllib.error.HTTPError as error:
        payload = error.read()
        try:
            result = json.loads(payload) if payload else None
        except json.JSONDecodeError:
            result = None
        return error.code, result


def require_status(label, actual, expected, result=None):
    if actual != expected:
        raise RuntimeError(
            f"{label}: expected HTTP {expected}, got HTTP {actual}: {result}"
        )
    return result


def register_and_login(label):
    username = "gameqa_" + uuid.uuid4().hex[:8]
    test_cleanup.add(username)
    email = username + "@example.test"

    MAILBOX.unlink(missing_ok=True)
    status, result = request("/v1/auth/register", "POST", {
        "username": username,
        "email": email,
        "password": password,
    })
    require_status(f"{label} registration", status, 202, result)

    for _ in range(100):
        if MAILBOX.exists() and MAILBOX.stat().st_size:
            break
        time.sleep(0.1)
    else:
        raise RuntimeError(f"{label}: verification email not found in .local-mail")

    link = MAILBOX.read_text().strip()
    verify_token = urllib.parse.parse_qs(
        urllib.parse.urlparse(link).query
    ).get("verify", [None])[0]
    if not verify_token:
        raise RuntimeError(f"{label}: invalid verification link")

    status, result = request(
        "/v1/auth/verify-email", "POST", {"token": verify_token}
    )
    require_status(f"{label} email verification", status, 200, result)

    status, result = request("/v1/auth/login", "POST", {
        "email": email,
        "password": password,
    })
    require_status(f"{label} login", status, 200, result)

    token = result.get("token") if result else None
    if not token:
        raise RuntimeError(f"{label}: login did not return a session token")

    print(f"PASS: {label} account registered, verified, and signed in.")
    return token, username


def contains_game_id(value, game_id):
    if isinstance(value, dict):
        if value.get("id") == game_id or value.get("game_id") == game_id:
            return True
        return any(contains_game_id(item, game_id) for item in value.values())

    if isinstance(value, list):
        return any(contains_game_id(item, game_id) for item in value)

    return False


def make_game_zip():
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr(
            "index.html",
            "<!doctype html><html><head><meta charset='utf-8'>"
            "<title>Katz-box API Test Game</title></head>"
            "<body><h1>Game build smoke test</h1>"
            "<script src='game.js'></script></body></html>",
        )
        archive.writestr(
            "game.js",
            "document.body.dataset.gameBuild = 'loaded';",
        )
    return buffer.getvalue()


def make_multipart(package):
    boundary = "----KatzBoxGames" + uuid.uuid4().hex
    chunks = []

    def field(name, value):
        chunks.extend([
            f"--{boundary}\r\n".encode(),
            f'Content-Disposition: form-data; name="{name}"\r\n\r\n'.encode(),
            value.encode(),
            b"\r\n",
        ])

    field("version", "1.0.0")
    field("platform", "web")
    field("release_notes", "Automated API integration test")

    chunks.extend([
        f"--{boundary}\r\n".encode(),
        b'Content-Disposition: form-data; name="file"; '
        b'filename="katz-box-api-test.zip"\r\n',
        b"Content-Type: application/zip\r\n\r\n",
        package,
        b"\r\n",
        f"--{boundary}--\r\n".encode(),
    ])

    return boundary, b"".join(chunks)


developer_token = None
game_id = None


def cleanup_game():
    if game_id is None or developer_token is None:
        return None

    try:
        status, result = request(
            f"/v1/games/{game_id}",
            "DELETE",
            {"confirmation": CONFIRM_DELETE},
            developer_token,
        )
        if status != 200 or not result or not result.get("deleted"):
            return f"Game {game_id} deletion failed: HTTP {status} — {result}"

        if result.get("cleanup_pending"):
            return f"Game {game_id} was deleted, but file cleanup is pending."

        print(
            "PASS: Test game deleted; "
            f"{result.get('builds_deleted', 0)} build(s) removed; "
            "no pending file cleanup."
        )
        return None
    except Exception as error:
        return f"Could not clean up test game {game_id}: {error}"


def run_tests():
    global developer_token, game_id

    print("\n1. Creating disposable developer and player accounts...")
    developer_token, developer_username = register_and_login("Developer")
    player_token, player_username = register_and_login("Player")

    title = "Katz-box Games API " + uuid.uuid4().hex[:10]
    game = {
        "title": title,
        "summary": "Automated browser-game API integration test.",
        "description": "Temporary game created and removed by the test suite.",
        "genre": "Other",
        "game_type": "browser",
        "ai_content_level": "none",
        "ai_features": False,
        "visibility": "private",
    }

    print("\n2. Checking authentication and game creation...")
    status, _ = request("/v1/games", "POST", game)
    require_status("Anonymous game creation", status, 401)

    status, result = request("/v1/games", "POST", game, developer_token)
    require_status("Create private browser game", status, 201, result)
    game_id = result.get("id") if result else None
    if not isinstance(game_id, int):
        raise RuntimeError(f"Game creation returned no valid ID: {result}")
    print(f"PASS: Private draft created (game {game_id}).")

    print("\n3. Checking publication and upload permissions...")
    status, result = request(
        f"/v1/games/{game_id}/publish", "POST", token=developer_token
    )
    require_status("Publish without a build", status, 409, result)

    package = make_game_zip()
    boundary, multipart = make_multipart(package)
    upload_path = f"/v1/games/{game_id}/builds"
    upload_type = f"multipart/form-data; boundary={boundary}"

    status, _ = request(
        upload_path, "POST", token=player_token,
        raw=multipart, content_type=upload_type,
    )
    require_status("Non-owner build upload", status, 404)
    print("PASS: Empty publication and non-owner upload are rejected.")

    status, result = request(
        upload_path, "POST", token=developer_token,
        raw=multipart, content_type=upload_type,
    )
    require_status("Upload browser ZIP", status, 201, result)
    build_id = result.get("id") if result else None
    if not isinstance(build_id, int):
        raise RuntimeError(f"Build upload returned no valid ID: {result}")
    print(f"PASS: Web build {build_id} uploaded.")

    expected_sha256 = hashlib.sha256(package).hexdigest()

    print("\n3a. Checking private build metadata and downloads...")
    status, dev_builds = request(
        f"/v1/games/{game_id}/builds", token=developer_token
    )
    require_status("Developer lists uploaded builds", status, 200, dev_builds)
    if (
        len(dev_builds) != 1
        or dev_builds[0].get("id") != build_id
        or dev_builds[0].get("status") != "uploaded"
        or dev_builds[0].get("sha256") != expected_sha256
        or dev_builds[0].get("file_size") != len(package)
    ):
        raise RuntimeError(f"Uploaded build metadata is incorrect: {dev_builds}")

    status, player_builds = request(
        f"/v1/games/{game_id}/builds", token=player_token
    )
    require_status("Non-owner lists private builds", status, 200, player_builds)
    if player_builds:
        raise RuntimeError("Private uploaded build was visible to another account.")

    status, download = request(
        f"/v1/games/{game_id}/builds/{build_id}/download",
        token=developer_token,
        expect_binary=True,
    )
    require_status("Developer downloads private build", status, 200, download)
    if download["body"] != package:
        raise RuntimeError("Downloaded private ZIP differs from uploaded bytes.")
    headers = download["headers"]
    if (
        headers.get("Content-Type") != "application/zip"
        or headers.get("Content-Length") != str(len(package))
        or headers.get("Cache-Control") != "private, no-store"
        or headers.get("X-Content-Type-Options") != "nosniff"
        or "katz-box-api-test.zip" not in headers.get("Content-Disposition", "")
    ):
        raise RuntimeError(f"Private download headers are incorrect: {headers}")

    status, _ = request(
        f"/v1/games/{game_id}/builds/{build_id}/download",
        token=player_token,
    )
    require_status("Non-owner downloads private build", status, 404)
    print("PASS: Private build metadata, checksum, download bytes and headers.")
    print("PASS: Non-owners cannot list or download private builds.")

    status, result = request(
        f"/v1/games/{game_id}/publish", "POST", token=developer_token
    )
    require_status("Publish private game", status, 200, result)
    if result.get("published") is not True or result.get("browser_builds") != 1:
        raise RuntimeError(f"Unexpected publish response: {result}")
    print("PASS: Browser build extracted and game published privately.")

    print("\n4. Checking private-game access...")
    status, result = request(f"/v1/games/{game_id}", token=developer_token)
    require_status("Developer reads private game", status, 200, result)
    if result.get("visibility") != "private" or result.get("status") != "published":
        raise RuntimeError(f"Private published game has unexpected state: {result}")

    status, _ = request(f"/v1/games/{game_id}")
    require_status("Anonymous private-game detail", status, 404)

    status, _ = request(f"/v1/games/{game_id}", token=player_token)
    require_status("Other account private-game detail", status, 404)

    status, private_results = request(
        "/v1/games?q=" + urllib.parse.quote(title, safe="")
    )
    require_status("Private game discovery query", status, 200, private_results)
    if contains_game_id(private_results, game_id):
        raise RuntimeError("Private game appeared in public discovery.")

    status, _ = request(
        f"/v1/games/{game_id}/claim", "POST", token=player_token
    )
    require_status("Claim private game", status, 404)

    status, _ = request(
        f"/v1/games/{game_id}/play-sessions",
        "POST",
        {"build_id": build_id},
        player_token,
    )
    require_status("Start private game session", status, 404)
    print("PASS: Private game is hidden, unclaimable, and not playable.")

    print("\n5. Making the game public and checking discovery...")
    public_game = dict(game)
    public_game["visibility"] = "public"

    status, result = request(
        f"/v1/games/{game_id}", "PUT", public_game, developer_token
    )
    require_status("Change visibility to public", status, 200, result)
    if result.get("visibility") != "public":
        raise RuntimeError(f"Visibility update was not applied: {result}")

    status, result = request(f"/v1/games/{game_id}")
    require_status("Anonymous public-game detail", status, 200, result)
    if result.get("visibility") != "public":
        raise RuntimeError(f"Public game detail reports wrong visibility: {result}")

    status, public_results = request(
        "/v1/games?q=" + urllib.parse.quote(title, safe="")
    )
    require_status("Public discovery query", status, 200, public_results)
    if not contains_game_id(public_results, game_id):
        raise RuntimeError("Published public game was not returned by discovery.")

    status, public_builds = request(f"/v1/games/{game_id}/builds")
    require_status("Anonymous lists public builds", status, 200, public_builds)
    if not any(
        item.get("id") == build_id and item.get("status") == "published"
        for item in public_builds
    ):
        raise RuntimeError(f"Public build was not listed: {public_builds}")

    status, download = request(
        f"/v1/games/{game_id}/builds/{build_id}/download",
        expect_binary=True,
    )
    require_status("Anonymous downloads public build", status, 200, download)
    if download["body"] != package:
        raise RuntimeError("Downloaded public ZIP differs from uploaded bytes.")

    headers = download["headers"]
    if (
        headers.get("Content-Type") != "application/zip"
        or headers.get("Content-Length") != str(len(package))
        or headers.get("Cache-Control") != "public, max-age=3600"
        or headers.get("X-Content-Type-Options") != "nosniff"
    ):
        raise RuntimeError(f"Public download headers are incorrect: {headers}")

    print("PASS: Public game and published build are discoverable.")
    print("PASS: Public ZIP download has correct bytes and cache/security headers.")

    print("\n5a. Checking wishlist eligibility and idempotency...")
    status, _ = request(
        f"/v1/games/{game_id}/wishlist", "POST", token=developer_token
    )
    require_status("Developer wishlists own game", status, 404)

    status, result = request(
        f"/v1/games/{game_id}/wishlist", "POST", token=player_token
    )
    require_status("Add game to wishlist", status, 200, result)
    if result.get("wishlisted") is not True:
        raise RuntimeError(f"Wishlist add failed: {result}")

    status, result = request(
        f"/v1/games/{game_id}/wishlist", "POST", token=player_token
    )
    require_status("Repeat wishlist add", status, 200, result)

    status, wishlist = request("/v1/games/wishlist", token=player_token)
    require_status("List wishlist", status, 200, wishlist)
    if not contains_game_id(wishlist, game_id):
        raise RuntimeError("Wishlisted game was not returned.")

    status, result = request(
        f"/v1/games/{game_id}/wishlist", "DELETE", token=player_token
    )
    require_status("Remove from wishlist", status, 200, result)
    if result.get("removed") is not True:
        raise RuntimeError(f"Wishlist removal failed: {result}")

    status, result = request(
        f"/v1/games/{game_id}/wishlist", "DELETE", token=player_token
    )
    require_status("Repeat wishlist removal", status, 200, result)
    if result.get("removed") is not False:
        raise RuntimeError(f"Repeated wishlist removal was not idempotent: {result}")

    status, wishlist = request("/v1/games/wishlist", token=player_token)
    require_status("Verify wishlist removal", status, 200, wishlist)
    if contains_game_id(wishlist, game_id):
        raise RuntimeError("Removed game remained in the wishlist.")
    print("PASS: Wishlist eligibility, duplicate add, listing, and removal.")

    print("\n6. Checking claiming and library access...")
    status, result = request(
        f"/v1/games/{game_id}/claim", "POST", token=player_token
    )
    require_status("Claim public game", status, 200, result)
    if result.get("owned") is not True:
        raise RuntimeError(f"Public game claim was not recorded: {result}")

    status, library = request("/v1/games/library", token=player_token)
    require_status("Player game library", status, 200, library)
    if not contains_game_id(library, game_id):
        raise RuntimeError("Claimed game was not added to the player's library.")
    print("PASS: Player claimed the game and it appears in the library.")

    status, _ = request(
        f"/v1/games/{game_id}/wishlist", "POST", token=player_token
    )
    require_status("Owner wishlists claimed game", status, 404)

    print("\n6a. Checking review eligibility, validation, and updates...")
    review_body = "Automated Games API review " + uuid.uuid4().hex

    status, _ = request(
        f"/v1/games/{game_id}/reviews",
        "POST",
        {"rating": 5, "body": review_body},
        developer_token,
    )
    require_status("Developer reviews own game", status, 403)

    status, _ = request(
        f"/v1/games/{game_id}/reviews",
        "POST",
        {"rating": 0, "body": review_body},
        player_token,
    )
    require_status("Reject invalid review rating", status, 400)

    status, result = request(
        f"/v1/games/{game_id}/reviews",
        "POST",
        {"rating": 3, "body": review_body},
        player_token,
    )
    require_status("Create player review", status, 200, result)
    review_id = result.get("review_id") if result else None
    if not isinstance(review_id, int):
        raise RuntimeError(f"Review creation returned no valid ID: {result}")

    status, result = request(
        f"/v1/games/{game_id}/reviews",
        "POST",
        {"rating": 5, "body": review_body + " updated"},
        player_token,
    )
    require_status("Update existing review", status, 200, result)
    if result.get("review_id") != review_id:
        raise RuntimeError("Review update created a duplicate review.")

    status, reviews = request(
        f"/v1/games/{game_id}/reviews", token=player_token
    )
    require_status("List game reviews", status, 200, reviews)
    review_items = reviews.get("reviews", [])
    if (
        reviews.get("review_count") != 1
        or reviews.get("average_rating") != 5
        or len(review_items) != 1
        or review_items[0].get("id") != review_id
        or review_items[0].get("is_mine") is not True
        or review_items[0].get("rating") != 5
    ):
        raise RuntimeError(f"Review summary or update is incorrect: {reviews}")

    status, result = request(
        f"/v1/games/{game_id}/reviews", "DELETE", token=player_token
    )
    require_status("Delete review", status, 200, result)
    if result.get("deleted") is not True:
        raise RuntimeError(f"Review deletion failed: {result}")

    status, result = request(
        f"/v1/games/{game_id}/reviews", "DELETE", token=player_token
    )
    require_status("Repeat review deletion", status, 200, result)
    if result.get("deleted") is not False:
        raise RuntimeError(f"Repeated review deletion was not idempotent: {result}")

    status, reviews = request(
        f"/v1/games/{game_id}/reviews", token=player_token
    )
    require_status("Verify review removal", status, 200, reviews)
    if reviews.get("review_count") != 0 or reviews.get("reviews"):
        raise RuntimeError(f"Deleted review remained visible: {reviews}")
    print("PASS: Review ownership, rating validation, upsert, and deletion.")

    print("\n7. Checking play-session tracking...")
    status, result = request(
        f"/v1/games/{game_id}/play-sessions",
        "POST",
        {"build_id": build_id},
        player_token,
    )
    require_status("Start public game session", status, 201, result)
    session_id = result.get("session_id") if result else None
    if not isinstance(session_id, int) or result.get("started") is not True:
        raise RuntimeError(f"Unexpected play-session response: {result}")

    time.sleep(1.1)
    status, result = request(
        f"/v1/games/play-sessions/{session_id}/heartbeat",
        "POST",
        token=player_token,
    )
    require_status("Heartbeat active session", status, 200, result)
    if result.get("active") is not True or result.get("played_seconds", 0) < 1:
        raise RuntimeError(f"Heartbeat did not record play time: {result}")

    status, result = request(
        f"/v1/games/play-sessions/{session_id}/stop",
        "POST",
        token=player_token,
    )
    require_status("Stop play session", status, 200, result)
    if result.get("stopped") is not True:
        raise RuntimeError(f"Play session did not stop: {result}")

    status, _ = request(
        f"/v1/games/play-sessions/{session_id}/heartbeat",
        "POST",
        token=player_token,
    )
    require_status("Heartbeat after stop", status, 404)

    status, recent = request("/v1/games/recently-played", token=player_token)
    require_status("Recently played list", status, 200, recent)
    if not contains_game_id(recent, game_id):
        raise RuntimeError("Played game was not added to recently played.")
    print("PASS: Session starts, records time, stops, and appears in history.")

    print("\n7a. Checking achievement unlocks and progress...")
    status, account_achievements = request(
        "/v1/games/achievements", token=player_token
    )
    require_status("List account achievements", status, 200, account_achievements)

    first_steps = next(
        (item for item in account_achievements
         if item.get("achievement_key") == "first_steps"),
        None,
    )
    if not first_steps or not first_steps.get("unlocked_at"):
        raise RuntimeError(
            f"First Steps account achievement was not unlocked: {first_steps}"
        )

    status, game_achievements = request(
        f"/v1/games/{game_id}/achievements", token=player_token
    )
    require_status("List game achievements", status, 200, game_achievements)

    first_launch = next(
        (item for item in game_achievements
         if item.get("achievement_key") == "first_launch"),
        None,
    )
    if not first_launch or not first_launch.get("unlocked_at"):
        raise RuntimeError(
            f"First Launch game achievement was not unlocked: {first_launch}"
        )

    status, profile_achievements = request(
        f"/v1/profiles/{player_username}/games-achievements",
        token=player_token,
    )
    require_status(
        "Read own profile achievements", status, 200, profile_achievements
    )
    profile_keys = {
        item.get("achievement_key") for item in profile_achievements
    }
    if not {"first_steps", "first_launch"}.issubset(profile_keys):
        raise RuntimeError(
            f"Profile achievement list is missing unlocked achievements: {profile_keys}"
        )

    status, _ = request(
        f"/v1/profiles/{player_username}/games-achievements",
        token=developer_token,
    )
    require_status("Other account reads private achievements", status, 403)

    status, _ = request(
        f"/v1/profiles/{player_username}/games-progression",
        token=developer_token,
    )
    require_status("Other account reads private progression", status, 403)

    status, progress = request("/v1/games/progression", token=player_token)
    require_status("Read player progression", status, 200, progress)

    expected_xp = (
        progress["owned_games"] * 20
        + progress["played_hours"] * 10
        + progress["completed_games"] * 100
        + progress["achievements_earned"] * 15
        + progress["games_played"] * 10
        + progress["seasonal_xp"]
    )
    if progress["total_xp"] != expected_xp:
        raise RuntimeError(
            f"Progression XP does not match its components: {progress}"
        )

    expected_level = 1
    while progress["total_xp"] >= 50 * expected_level * (expected_level + 1):
        expected_level += 1
    if progress["level"] != expected_level:
        raise RuntimeError(f"Progression level is incorrect: {progress}")

    if (
        progress["owned_games"] != 1
        or progress["games_played"] != 1
        or progress["completed_games"] != 0
        or progress["achievements_earned"] < 2
    ):
        raise RuntimeError(f"Unexpected fresh-player progression: {progress}")

    status, profile_progress = request(
        f"/v1/profiles/{player_username}/games-progression",
        token=player_token,
    )
    require_status("Read own profile progression", status, 200, profile_progress)
    if (
        profile_progress.get("total_xp") != progress["total_xp"]
        or profile_progress.get("level") != progress["level"]
    ):
        raise RuntimeError("Profile progression differs from account progression.")

    print("\n7a. Checking current seasonal badges and leaderboard privacy...")
    status, season_state = request(
        "/v1/games/seasons/current", token=player_token
    )
    require_status("Read current game season", status, 200, season_state)

    season = season_state.get("season")
    if not season:
        raise RuntimeError("Expected an active seeded game season.")

    first_season_badge = next(
        (item for item in season_state.get("badges", [])
         if item.get("badge_key") == "first_steps"),
        None,
    )
    if (
        not first_season_badge
        or first_season_badge.get("current_value", 0) < 1
        or first_season_badge.get("reward_points") != 10
        or not first_season_badge.get("unlocked_at")
    ):
        raise RuntimeError(
            f"First seasonal badge was not correctly earned: {first_season_badge}"
        )

    season_earned = season_state.get("earned_badges", [])
    if not any(
        item.get("badge_key") == "first_steps"
        and item.get("reward_points") == 10
        for item in season_earned
    ):
        raise RuntimeError("First seasonal badge is missing from earned badges.")

    status, profile_season_badges = request(
        f"/v1/profiles/{player_username}/games-season-badges",
        token=player_token,
    )
    require_status(
        "Read own profile seasonal badges", status, 200, profile_season_badges
    )
    if not any(
        item.get("badge_key") == "first_steps"
        and item.get("reward_points") == 10
        for item in profile_season_badges
    ):
        raise RuntimeError("First seasonal badge is missing from the profile.")

    if progress["seasonal_xp"] != sum(
        item.get("reward_points", 0) for item in profile_season_badges
    ):
        raise RuntimeError(
            "Seasonal XP does not match the player's earned badge rewards."
        )

    status, _ = request(
        f"/v1/profiles/{player_username}/games-season-badges",
        token=developer_token,
    )
    require_status("Other account reads private seasonal badges", status, 403)

    status, _ = request(
        "/v1/games/seasons/leaderboard"
    )
    require_status("Read private seasonal leaderboard", status, 200)
    _, private_leaderboard = request("/v1/games/seasons/leaderboard")
    private_entries = private_leaderboard.get("entries", [])
    if any(item.get("username") == player_username for item in private_entries):
        raise RuntimeError("Private player appeared on the seasonal leaderboard.")

    status, _ = request(
        "/v1/profile/games-activity",
        "PUT",
        {"public": True},
    )
    require_status("Anonymous gaming-privacy update", status, 401)

    status, result = request(
        "/v1/profile/games-activity",
        "PUT",
        {"public": True},
        player_token,
    )
    require_status("Make gaming activity public", status, 200, result)
    if result.get("games_activity_public") is not True:
        raise RuntimeError(f"Public gaming-privacy update failed: {result}")

    status, public_leaderboard = request("/v1/games/seasons/leaderboard")
    require_status("Read public seasonal leaderboard", status, 200, public_leaderboard)
    public_entries = public_leaderboard.get("entries", [])
    player_entry = next(
        (item for item in public_entries
         if item.get("username") == player_username),
        None,
    )
    if not player_entry:
        raise RuntimeError("Public player was not added to the seasonal leaderboard.")

    if (
        player_entry.get("rank", 0) < 1
        or player_entry.get("unique_games") != 1
        or player_entry.get("owned_games") != 1
        or player_entry.get("achievements_earned") < 2
        or player_entry.get("badges_earned") != 1
        or player_entry.get("badge_points") != 10
    ):
        raise RuntimeError(f"Seasonal leaderboard metrics are incorrect: {player_entry}")

    expected_season_points = (
        player_entry["unique_games"] * 10
        + player_entry["played_hours"] * 10
        + player_entry["completed_games"] * 100
        + player_entry["achievements_earned"] * 15
        + player_entry["owned_games"] * 20
        + player_entry["badge_points"]
    )
    if player_entry["season_points"] != expected_season_points:
        raise RuntimeError(
            f"Seasonal leaderboard score is incorrect: {player_entry}"
        )

    status, public_profile_progress = request(
        f"/v1/profiles/{player_username}/games-progression",
        token=developer_token,
    )
    require_status(
        "Other account reads public progression",
        status, 200, public_profile_progress,
    )

    status, result = request(
        "/v1/profile/games-activity",
        "PUT",
        {"public": False},
        player_token,
    )
    require_status("Restore private gaming activity", status, 200, result)
    if result.get("games_activity_public") is not False:
        raise RuntimeError(f"Private gaming-privacy update failed: {result}")

    status, private_leaderboard = request("/v1/games/seasons/leaderboard")
    require_status("Verify leaderboard privacy restoration", status, 200, private_leaderboard)
    if any(
        item.get("username") == player_username
        for item in private_leaderboard.get("entries", [])
    ):
        raise RuntimeError("Player remained visible after restoring private activity.")

    print("PASS: Seasonal first-steps badge awards 10 XP.")
    print("PASS: Profile seasonal badges and reward totals are consistent.")
    print("PASS: Leaderboard respects privacy opt-in and opt-out.")

    print("PASS: First-launch achievements unlock and profile stats stay private.")
    print(
        "PASS: XP components and level calculation match "
        f"(total {progress['total_xp']} XP, level {progress['level']})."
    )

    print("\n7b. Checking game completion and reversible XP...")
    status, _ = request(
        f"/v1/games/{game_id}/complete", "POST", token=developer_token
    )
    require_status("Developer marks game complete", status, 403)

    status, result = request(
        f"/v1/games/{game_id}/complete", "POST", token=player_token
    )
    require_status("Mark owned game complete", status, 200, result)
    if result.get("completed") is not True:
        raise RuntimeError(f"Game completion failed: {result}")
    completed_at = result.get("completed_at")

    status, repeated = request(
        f"/v1/games/{game_id}/complete", "POST", token=player_token
    )
    require_status("Repeat game completion", status, 200, repeated)
    if repeated.get("completed_at") != completed_at:
        raise RuntimeError("Repeated completion changed the original completion time.")

    status, completed_progress = request(
        "/v1/games/progression", token=player_token
    )
    require_status("Progression after completion", status, 200, completed_progress)
    base_xp_before = progress["total_xp"] - progress["seasonal_xp"]
    base_xp_after = (
        completed_progress["total_xp"] - completed_progress["seasonal_xp"]
    )
    if (
        completed_progress["completed_games"] != 1
        or base_xp_after != base_xp_before + 100
    ):
        raise RuntimeError(
            f"Completion did not award exactly 100 base XP: {completed_progress}"
        )

    status, completed_season = request(
        "/v1/games/seasons/current", token=player_token
    )
    require_status("Read season after completion", status, 200, completed_season)

    completion_badge = next(
        (item for item in completed_season.get("badges", [])
         if item.get("badge_key") == "completionist"),
        None,
    )
    if (
        not completion_badge
        or completion_badge.get("current_value", 0) < 1
        or completion_badge.get("reward_points") != 25
        or not completion_badge.get("unlocked_at")
    ):
        raise RuntimeError(
            f"Completionist seasonal badge was not earned: {completion_badge}"
        )

    if (
        completed_progress["seasonal_xp"] != progress["seasonal_xp"] + 25
        or completed_progress["total_xp"] - progress["total_xp"] != 125
    ):
        raise RuntimeError(
            f"Completion XP and seasonal reward do not total 125: {completed_progress}"
        )

    status, result = request(
        f"/v1/games/{game_id}/complete", "DELETE", token=player_token
    )
    require_status("Unmark game completion", status, 200, result)
    if result.get("removed") is not True or result.get("completed") is not False:
        raise RuntimeError(f"Game completion was not removed: {result}")

    status, result = request(
        f"/v1/games/{game_id}/complete", "DELETE", token=player_token
    )
    require_status("Repeat completion removal", status, 200, result)
    if result.get("removed") is not False:
        raise RuntimeError(f"Repeated completion removal was not idempotent: {result}")

    status, restored_progress = request(
        "/v1/games/progression", token=player_token
    )
    require_status("Progression after completion removal", status, 200, restored_progress)
    restored_base_xp = (
        restored_progress["total_xp"] - restored_progress["seasonal_xp"]
    )
    if (
        restored_progress["completed_games"] != 0
        or restored_base_xp != base_xp_before
        or restored_progress["seasonal_xp"] != completed_progress["seasonal_xp"]
    ):
        raise RuntimeError(
            f"Completion removal did not restore base progression or preserve earned seasonal badges: {restored_progress}"
        )
    print("PASS: Completion awards 100 base XP and a 25 XP seasonal badge.")
    print("PASS: Completion removal reverses base XP but preserves earned seasonal rewards.")

    print("\n8. Checking private visibility revocation...")
    status, result = request(
        f"/v1/games/{game_id}", "PUT", game, developer_token
    )
    require_status("Change visibility back to private", status, 200, result)

    status, _ = request(f"/v1/games/{game_id}")
    require_status("Anonymous access after privatization", status, 404)

    # A previous claimant retains owned-game detail access by design.
    status, result = request(f"/v1/games/{game_id}", token=player_token)
    require_status("Claimant reads owned private game", status, 200, result)
    if result.get("is_owned") is not True:
        raise RuntimeError("Claimant lost ownership metadata after privatization.")

    status, _ = request(
        f"/v1/games/{game_id}/play-sessions",
        "POST",
        {"build_id": build_id},
        player_token,
    )
    require_status("Start session after privatization", status, 404)

    status, private_results = request(
        "/v1/games?q=" + urllib.parse.quote(title, safe="")
    )
    require_status("Discovery after privatization", status, 200, private_results)
    if contains_game_id(private_results, game_id):
        raise RuntimeError("Private game remained visible in public discovery.")

    status, owned_builds = request(
        f"/v1/games/{game_id}/builds", token=player_token
    )
    require_status("Claimant lists private game build", status, 200, owned_builds)
    if not any(item.get("id") == build_id for item in owned_builds):
        raise RuntimeError("Existing owner lost access to their claimed game's build.")

    status, download = request(
        f"/v1/games/{game_id}/builds/{build_id}/download",
        token=player_token,
        expect_binary=True,
    )
    require_status("Claimant downloads private game build", status, 200, download)
    if download["body"] != package:
        raise RuntimeError("Claimant's private build download is incorrect.")

    status, _ = request(
        f"/v1/games/{game_id}/builds/{build_id}/download"
    )
    require_status("Anonymous downloads privatized build", status, 404)

    print("PASS: Public detail, discovery, and new play access are revoked.")
    print("PASS: Existing owners retain access to claimed-game builds.")

    print("\n9. Checking build deletion authorization and cleanup...")
    confirmation = {"confirmation": CONFIRM_DELETE}

    status, _ = request(
        f"/v1/games/{game_id}/builds/{build_id}",
        "DELETE",
        confirmation,
        player_token,
    )
    require_status("Non-developer deletes build", status, 404)

    status, _ = request(
        f"/v1/games/{game_id}/builds/{build_id}",
        "DELETE",
        {"confirmation": "wrong confirmation"},
        developer_token,
    )
    require_status("Build deletion with wrong confirmation", status, 400)

    status, result = request(
        f"/v1/games/{game_id}/builds/{build_id}",
        "DELETE",
        confirmation,
        developer_token,
    )
    require_status("Developer deletes build", status, 200, result)
    if (
        result.get("deleted") is not True
        or result.get("build_id") != build_id
        or result.get("cleanup_pending") is not False
    ):
        raise RuntimeError(f"Build deletion or cleanup failed: {result}")

    status, remaining_builds = request(
        f"/v1/games/{game_id}/builds", token=developer_token
    )
    require_status("List builds after deletion", status, 200, remaining_builds)
    if any(item.get("id") == build_id for item in remaining_builds):
        raise RuntimeError("Deleted build remained in the build listing.")

    status, _ = request(
        f"/v1/games/{game_id}/builds/{build_id}/download",
        token=developer_token,
    )
    require_status("Download deleted build", status, 404)

    print("PASS: Build deletion enforces developer ownership and confirmation.")
    print("PASS: Deleted ZIP and published build files are no longer accessible.")
    print("\nALL GAMES API INTEGRATION CHECKS PASSED.")


try:
    run_tests()
except BaseException:
    cleanup_problem = cleanup_game()
    if cleanup_problem:
        print("CLEANUP WARNING: " + cleanup_problem, file=sys.stderr)
    raise
else:
    cleanup_problem = cleanup_game()
    if cleanup_problem:
        raise RuntimeError(cleanup_problem)
