import json
import secrets
import time
import urllib.parse
import urllib.request
import urllib.error
from http.cookies import SimpleCookie
from pathlib import Path
from test_account_cleanup import TestAccountCleanup

test_cleanup = TestAccountCleanup()

API = "http://127.0.0.1:3000"
MAILBOX = Path(".local-mail")

def request(path, method="GET", data=None, headers=None):
    body = json.dumps(data).encode() if data is not None else None
    req = urllib.request.Request(
        API + path,
        data=body,
        method=method,
        headers=headers or {},
    )
    try:
        with urllib.request.urlopen(req, timeout=10) as response:
            return response.status, response.headers, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.headers, error.read()

print("\n1. Testing registration and verified browser session...")
suffix = secrets.token_hex(6)
username = "sec" + suffix
test_cleanup.add(username)
email = suffix + "@example.test"
password = "KatzBoxSecurityTest!2026"

MAILBOX.unlink(missing_ok=True)
status, _, body = request(
    "/v1/auth/register",
    "POST",
    {
        "username": username,
        "email": email,
        "password": password,
    },
    {"Content-Type": "application/json"},
)
assert status == 202, f"Registration failed: HTTP {status} {body.decode()}"
print("PASS: Registration accepted without creating a session.")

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
assert verify_token, "Verification link did not contain a token."

status, _, body = request(
    "/v1/auth/verify-email",
    "POST",
    {"token": verify_token},
    {"Content-Type": "application/json"},
)
assert status == 200, f"Email verification failed: HTTP {status} {body.decode()}"
print("PASS: Email verified.")

status, headers, body = request(
    "/v1/auth/login",
    "POST",
    {"email": email, "password": password},
    {
        "Content-Type": "application/json",
        "X-Katzbox-Client": "web",
    },
)
assert status == 200, f"Browser login failed: HTTP {status} {body.decode()}"
cookie_header = headers.get("Set-Cookie")
assert cookie_header, "Browser login did not set a session cookie."

cookie = SimpleCookie()
cookie.load(cookie_header)
session = cookie.get("katzbox_session")
assert session, "Session cookie was missing."
assert "httponly" in cookie_header.lower(), "Session cookie is not HttpOnly."
print("PASS: Verified browser login issued an HttpOnly session cookie.")

print("\n2. Testing rejection of an unapproved Origin...")
status, _, _ = request(
    "/v1/posts",
    "POST",
    {"text": "CSRF test"},
    {
        "Content-Type": "application/json",
        "Cookie": f"katzbox_session={session.value}",
        "Origin": "https://attacker.example",
    },
)
assert status == 403, f"Expected HTTP 403, received HTTP {status}"
print("PASS: Cookie-authenticated write rejected for unapproved Origin.")

print("\n3. Testing login rate limit...")
for attempt in range(1, 5):
    status, _, _ = request(
        "/v1/auth/login",
        "POST",
        {
            "email": "missing-" + suffix + "@example.test",
            "password": "IncorrectPassword!2026",
        },
        {"Content-Type": "application/json"},
    )
    assert status == 401, (
        f"Attempt {attempt}: expected HTTP 401, received HTTP {status}"
    )
    print(f"PASS: Invalid login attempt {attempt} returned HTTP 401.")

status, _, _ = request(
    "/v1/auth/login",
    "POST",
    {
        "email": "missing-" + suffix + "@example.test",
        "password": "IncorrectPassword!2026",
    },
    {"Content-Type": "application/json"},
)
assert status == 429, f"Expected HTTP 429 on attempt 5, received HTTP {status}"
print("PASS: Fifth total login attempt was rate-limited with HTTP 429.")

print("\nALL NEW SECURITY CHECKS PASSED.")
print("No passwords or session tokens were printed.")
