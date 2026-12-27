import getpass
import json
import os
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
import http.cookiejar
from pathlib import Path

API = "http://127.0.0.1:3000"
WEB_ORIGIN = "http://127.0.0.1:5173"

def fail(message):
    raise RuntimeError(message)

def db_command(sql):
    env = os.environ.copy()
    values = {}

    for line in Path(".env").read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        values[key.strip()] = value.strip().strip("'\"")

    url = values.get("DATABASE_URL")
    if not url:
        fail("DATABASE_URL is missing from .env.")

    parsed = urllib.parse.urlsplit(url)
    if not parsed.hostname or not parsed.path:
        fail("DATABASE_URL could not be parsed.")

    env.update({
        "PGHOST": parsed.hostname,
        "PGPORT": str(parsed.port or 5432),
        "PGUSER": urllib.parse.unquote(parsed.username or ""),
        "PGPASSWORD": urllib.parse.unquote(parsed.password or ""),
        "PGDATABASE": parsed.path.lstrip("/"),
    })

    query = urllib.parse.parse_qs(parsed.query)
    if "sslmode" in query:
        env["PGSSLMODE"] = query["sslmode"][0]

    result = subprocess.run(
        ["psql", "-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-c", sql],
        env=env, text=True, capture_output=True
    )
    if result.returncode:
        fail("Database operation failed: " + result.stderr.strip())
    return result.stdout.strip()

def request(opener, path, method="GET", data=None):
    body = None if data is None else json.dumps(data).encode()
    headers = {
        "Accept": "application/json",
        "Origin": WEB_ORIGIN,
        "X-Katzbox-Client": "web",
    }
    if body is not None:
        headers["Content-Type"] = "application/json"

    req = urllib.request.Request(
        API + path, data=body, headers=headers, method=method
    )
    try:
        with opener.open(req, timeout=10) as response:
            raw = response.read()
            return response.status, json.loads(raw) if raw else {}
    except urllib.error.HTTPError as error:
        raw = error.read().decode(errors="replace")
        fail(f"{method} {path} returned HTTP {error.code}: {raw}")

def main():
    print("Katz-box notification smoke test")
    identifier = input("Your account email or username: ").strip()
    if "@" in identifier:
        email = identifier
    else:
        safe_username = identifier.replace("'", "''")
        email = db_command(
            "SELECT email FROM users "
            f"WHERE username = '{safe_username}' "
            "AND email_verified = TRUE LIMIT 1;"
        )
        if not email:
            fail("No verified account found with that username.")
    password = getpass.getpass("Your account password (hidden): ")

    cookies = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(
        urllib.request.HTTPCookieProcessor(cookies)
    )

    print("\n[1/5] Signing in...")
    request(opener, "/v1/auth/login", "POST", {
        "email": email,
        "password": password
    })

    _, user = request(opener, "/v1/auth/me")
    user_id = int(user["id"])
    print("Signed in successfully.")

    test_id = None
    try:
        print("[2/5] Creating a temporary test notification...")
        sql = (
            "INSERT INTO notifications "
            "(recipient_id, actor_id, kind) "
            f"VALUES ({user_id}, {user_id}, 'follow') RETURNING id;"
        )
        test_id = int(db_command(sql).splitlines()[-1])
        print("Temporary notification created.")

        print("[3/5] Checking notification list and unread count...")
        _, data = request(opener, "/v1/notifications")
        rows = data.get("notifications", [])
        matching = [row for row in rows if int(row["id"]) == test_id]

        if not matching:
            fail("The test notification was not returned by the API.")
        if int(data.get("unread_count", -1)) < 1:
            fail("Unread count did not increase.")

        print("Notification appeared; unread count:", data["unread_count"])

        print("[4/5] Marking notifications as read...")
        request(opener, "/v1/notifications/read", "POST", {})

        _, data = request(opener, "/v1/notifications")
        if int(data.get("unread_count", -1)) != 0:
            fail("Unread count was not zero after marking as read.")

        matching = [
            row for row in data.get("notifications", [])
            if int(row["id"]) == test_id
        ]
        if not matching or not matching[0].get("read_at"):
            fail("The test notification does not show a read timestamp.")

        print("Read status and unread count verified.")

        print("[5/5] Cleaning up test notification...")
    finally:
        if test_id is not None:
            db_command(f"DELETE FROM notifications WHERE id = {test_id};")
            print("Temporary test notification removed.")

    print("\nPASS: notification list, unread count, and mark-read flow work.")

if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print("\nFAIL:", error)
        sys.exit(1)
