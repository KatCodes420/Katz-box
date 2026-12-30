import getpass
import json
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from pathlib import Path
from test_account_cleanup import TestAccountCleanup

test_cleanup = TestAccountCleanup()

BASE = "http://127.0.0.1:3000"
MAILBOX = Path(".local-mail")
username = "kb" + uuid.uuid4().hex[:10]
test_cleanup.add(username)
email = username + "@example.test"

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

MAILBOX.unlink(missing_ok=True)

print("1. Registering account...")
status, result = request("/v1/auth/register", "POST", {
    "username": username, "email": email, "password": password
})
if status != 202:
    raise SystemExit(f"Registration failed: HTTP {status} — {result}")
print("PASS: Registration accepted.")

print("2. Checking unverified login is blocked...")
status, _ = request("/v1/auth/login", "POST", {"email": email, "password": password})
if status != 403:
    raise SystemExit(f"Expected HTTP 403, received {status}.")
print("PASS: Unverified login rejected.")

print("3. Waiting for verification link...")
for _ in range(100):
    if MAILBOX.exists() and MAILBOX.stat().st_size:
        break
    time.sleep(0.1)
else:
    raise SystemExit("No verification link appeared in .local-mail.")

link = MAILBOX.read_text().strip()
token = urllib.parse.parse_qs(urllib.parse.urlparse(link).query).get("verify", [None])[0]
if not token:
    raise SystemExit("Invalid verification link in .local-mail.")

print("4. Verifying email...")
status, result = request("/v1/auth/verify-email", "POST", {"token": token})
if status != 200:
    raise SystemExit(f"Verification failed: HTTP {status} — {result}")
print("PASS: Email verified.")

print("5. Signing in...")
status, result = request("/v1/auth/login", "POST", {"email": email, "password": password})
if status != 200 or not result or not result.get("token"):
    raise SystemExit(f"Login failed: HTTP {status} — {result}")
token = result["token"]
print("PASS: Verified account signed in.")

print("6. Checking session...")
status, result = request("/v1/auth/me", token=token)
if status != 200 or result.get("username") != username:
    raise SystemExit(f"Session check failed: HTTP {status}")
print("PASS: Session identifies the account.")

print("7. Logging out and checking revocation...")
status, _ = request("/v1/auth/logout", "POST", token=token)
if status != 204:
    raise SystemExit(f"Logout failed: HTTP {status}")
status, _ = request("/v1/auth/me", token=token)
if status != 401:
    raise SystemExit(f"Revoked session accepted: HTTP {status}")
print("PASS: Session revoked.")

print("\nALL EMAIL-VERIFICATION AUTH TESTS PASSED.")
print("Test account:", username, email)
