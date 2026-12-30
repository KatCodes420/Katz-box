import getpass
import json
import urllib.error
import urllib.parse
import urllib.request
import uuid
import time
from pathlib import Path
from test_account_cleanup import TestAccountCleanup

test_cleanup = TestAccountCleanup()

BASE = "http://127.0.0.1:3000"
MAILBOX = Path(".local-mail")
username = "post" + uuid.uuid4().hex[:10]
test_cleanup.add(username)
email = username + "@example.test"
print(f"Temporary test account: {username} ({email})")
password = getpass.getpass("Temporary test password (12-128 characters): ")

if not 12 <= len(password.encode()) <= 128:
    raise SystemExit("Password must be 12-128 bytes.")

def request(path, method="GET", body=None, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=10) as response:
            raw = response.read()
            return response.status, json.loads(raw) if raw else None
    except urllib.error.HTTPError as error:
        raw = error.read()
        try:
            result = json.loads(raw) if raw else None
        except json.JSONDecodeError:
            result = None
        return error.code, result

print("\n1. Registering test account...")
MAILBOX.unlink(missing_ok=True)
status, result = request("/v1/auth/register", "POST", {
    "username": username, "email": email, "password": password
})
if status != 202:
    raise SystemExit(f"Registration failed: HTTP {status} — {result}")
print("PASS: Registration accepted.")

print("\n2. Verifying email...")
for _ in range(100):
    if MAILBOX.exists() and MAILBOX.stat().st_size:
        break
    time.sleep(0.1)
else:
    raise SystemExit("No verification link appeared in .local-mail.")

link = MAILBOX.read_text().strip()
verify_token = urllib.parse.parse_qs(
    urllib.parse.urlparse(link).query
).get("verify", [None])[0]
if not verify_token:
    raise SystemExit("Invalid verification link.")

status, result = request("/v1/auth/verify-email", "POST", {"token": verify_token})
if status != 200:
    raise SystemExit(f"Email verification failed: HTTP {status} — {result}")
print("PASS: Email verified.")

print("\n3. Signing in...")
status, result = request("/v1/auth/login", "POST", {
    "email": email, "password": password
})
if status != 200 or not result or not result.get("token"):
    raise SystemExit(f"Login failed: HTTP {status} — {result}")
token = result["token"]
print("PASS: Verified test account signed in.")

post_text = "Authenticated Katz-box security test " + uuid.uuid4().hex

print("\n4. Attempting to publish without login...")
status, _ = request("/v1/posts", "POST", {"text": post_text})
if status != 401:
    raise SystemExit(f"Expected 401, received HTTP {status}")
print("PASS: Anonymous publishing rejected.")

print("\n5. Attempting to impersonate another author...")
status, post = request("/v1/posts", "POST", {
    "text": post_text,
    "name": "Forged Admin",
    "handle": "@administrator",
    "avatar": "A"
}, token)
if status != 201:
    raise SystemExit(f"Authenticated publishing failed: HTTP {status} — {post}")

if post.get("name") != username or post.get("handle") != "@" + username:
    raise SystemExit("FAIL: Server did not derive author from the session.")
print("PASS: Post published under the authenticated account.")
print("PASS: Forged author details were ignored.")

print("\n6. Checking public feed...")
status, feed = request("/v1/posts")
if status != 200 or not any(p.get("id") == post.get("id") for p in feed):
    raise SystemExit("Public feed did not return the new post.")
print("PASS: Public feed remains readable without login.")

print("\n7. Signing out...")
status, _ = request("/v1/auth/logout", "POST", token=token)
if status != 204:
    raise SystemExit(f"Logout failed: HTTP {status}")
print("PASS: Session revoked.")

print("\n8. Trying to publish with revoked session...")
status, _ = request("/v1/posts", "POST", {
    "text": "This should never be published."
}, token)
if status != 401:
    raise SystemExit(f"Expected 401 after logout, received HTTP {status}")
print("PASS: Revoked sessions cannot publish.")

print("\nALL POST SECURITY TESTS PASSED.")
print("No access tokens were printed.")
