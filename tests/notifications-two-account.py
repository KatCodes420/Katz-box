import getpass
import json
import os
import re
import secrets
import string
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import http.cookiejar
from pathlib import Path

API = "http://127.0.0.1:3000"
MAILBOX = Path(".local-mail")
ORIGIN = "http://127.0.0.1:5173"

def check(condition, message):
    if not condition:
        raise RuntimeError(message)

def api_client():
    jar = http.cookiejar.CookieJar()
    return urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))

def request(client, path, method="GET", data=None):
    body = None if data is None else json.dumps(data).encode()
    headers = {"Accept": "application/json", "Origin": ORIGIN}
    if body is not None:
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(
        API + path, data=body, headers=headers, method=method
    )
    try:
        with client.open(req, timeout=15) as response:
            raw = response.read()
            return response.status, json.loads(raw) if raw else {}
    except urllib.error.HTTPError as e:
        detail = e.read().decode(errors="replace")
        raise RuntimeError(f"{method} {path}: HTTP {e.code}: {detail}")

def db_env():
    values = {}
    for line in Path(".env").read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#") and "=" in line:
            k, v = line.split("=", 1)
            values[k.strip()] = v.strip().strip("'\"")
    parsed = urllib.parse.urlsplit(values["DATABASE_URL"])
    env = os.environ.copy()
    env.update({
        "PGHOST": parsed.hostname or "127.0.0.1",
        "PGPORT": str(parsed.port or 5432),
        "PGUSER": urllib.parse.unquote(parsed.username or ""),
        "PGPASSWORD": urllib.parse.unquote(parsed.password or ""),
        "PGDATABASE": parsed.path.lstrip("/"),
    })
    return env

def db(sql):
    result = subprocess.run(
        ["psql", "-X", "-q", "-A", "-t", "-v",
         "ON_ERROR_STOP=1", "-c", sql],
        env=db_env(), capture_output=True, text=True
    )
    if result.returncode:
        raise RuntimeError("Database cleanup/query failed: " + result.stderr.strip())
    return result.stdout.strip()

def verification_token(email):
    deadline = time.time() + 30
    while time.time() < deadline:
        if MAILBOX.exists():
            link = MAILBOX.read_text().strip()
            token = urllib.parse.parse_qs(
                urllib.parse.urlparse(link).query
            ).get("verify", [None])[0]
            if token:
                return token
        time.sleep(0.25)
    raise RuntimeError(
        f"Verification email for {email} did not appear in .local-mail."
    )

def make_account(label, suffix):
    username = f"notify_{label}_{suffix}"
    email = f"{username}@katzbox.test"
    password = "Kb-" + secrets.token_urlsafe(24) + "!"
    client = api_client()

    print(f"Registering temporary account {label}...")
    MAILBOX.unlink(missing_ok=True)
    request(client, "/v1/auth/register", "POST", {
        "username": username,
        "email": email,
        "password": password
    })

    print(f"Verifying temporary account {label} using the local development mailbox...")
    token = verification_token(email)
    request(client, "/v1/auth/verify-email", "POST", {"token": token})

    print(f"Signing in temporary account {label}...")
    request(client, "/v1/auth/login", "POST", {
        "email": email,
        "password": password
    })
    _, me = request(client, "/v1/auth/me")
    return {"username": username, "client": client, "id": int(me["id"])}

def main():
    suffix = secrets.token_hex(4)
    accounts = []
    print("Katz-box two-account notification integration test")
    try:
        a = make_account("a", suffix)
        accounts.append(a)
        b = make_account("b", suffix)
        accounts.append(b)

        print("\n[1/5] Account B follows account A...")
        request(b["client"], "/v1/profiles/" + a["username"] + "/follow", "POST", {})

        print("[2/5] Account A publishes a test post...")
        _, post = request(a["client"], "/v1/posts", "POST", {
            "text": "Automated notification integration test " + suffix,
            "tags": ""
        })
        post_id = int(post["id"])

        print("[3/5] Account B likes and comments on A's post...")
        request(b["client"], f"/v1/posts/{post_id}/like", "POST", {})
        request(b["client"], f"/v1/posts/{post_id}/comments", "POST", {
            "body": "Automated test comment " + suffix
        })

        print("[4/5] Checking account A's notifications...")
        _, data = request(a["client"], "/v1/notifications")
        rows = data.get("notifications", [])
        relevant = [
            row for row in rows
            if row.get("actor_username") == b["username"]
        ]
        kinds = {row.get("kind") for row in relevant}
        expected = {"follow", "like", "comment"}
        missing = expected - kinds
        check(not missing, "Missing notification types: " + ", ".join(sorted(missing)))
        check(int(data.get("unread_count", 0)) >= 3,
              "Unread count did not include all three events.")
        print("PASS: follow, like, and comment notifications received.")
        print("Unread count:", data["unread_count"])

        print("[5/5] Marking account A's notifications as read...")
        request(a["client"], "/v1/notifications/read", "POST", {})
        _, after = request(a["client"], "/v1/notifications")
        check(int(after.get("unread_count", -1)) == 0,
              "Unread count did not return to zero.")
        print("PASS: mark-read endpoint cleared unread count.")

        print("\nPASS: two-account notification integration test completed.")

    finally:
        if accounts:
            ids = ",".join(str(a["id"]) for a in accounts)
            print("\nCleaning up temporary accounts and their test data...")
            db(f"DELETE FROM users WHERE id IN ({ids});")
            print("Temporary accounts and cascading test data removed.")

if __name__ == "__main__":
    try:
        main()
    except Exception as e:
        print("\nFAIL:", e)
        sys.exit(1)
