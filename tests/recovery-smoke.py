import json
import secrets
import time
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
from pathlib import Path
from test_account_cleanup import TestAccountCleanup

test_cleanup = TestAccountCleanup()
from urllib.error import HTTPError
from urllib.parse import urlparse, parse_qs
from urllib.request import Request, urlopen

BASE = "http://127.0.0.1:3000"
MAILBOX = Path(".local-mail")
OLD_PASSWORD = "KatzBoxOldPassword!2026"
NEW_PASSWORD = "KatzBoxNewPassword!2026"


def request(method, path, payload=None, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"

    data = json.dumps(payload).encode() if payload is not None else None
    req = Request(BASE + path, data=data, headers=headers, method=method)

    try:
        with urlopen(req, timeout=10) as response:
            return response.status, response.read()
    except HTTPError as error:
        return error.code, error.read()


def mailbox_token(purpose):
    for _ in range(50):
        if MAILBOX.exists():
            link = MAILBOX.read_text().strip()
            query = parse_qs(urlparse(link).query)
            token = query.get(purpose, [None])[0]
            if token:
                return token
        time.sleep(0.1)
    raise AssertionError(f"No {purpose} link appeared in the local mailbox.")


def expect(status, expected, message):
    assert status == expected, f"{message}: expected HTTP {expected}, got HTTP {status}"


username = "recovery_" + secrets.token_hex(4)


test_cleanup.add(username)
email = username + "@example.org"

print("1. Registering a temporary test account...")
MAILBOX.unlink(missing_ok=True)

status, body = request("POST", "/v1/auth/register", {
    "username": username,
    "email": email,
    "password": OLD_PASSWORD,
})
expect(status, 202, "Registration")
print("PASS: Registration accepted.")

print("2. Verifying the account...")
verify_token = mailbox_token("verify")
status, _ = request("POST", "/v1/auth/verify-email", {"token": verify_token})
expect(status, 200, "Email verification")
print("PASS: Email verified.")

print("3. Signing in to create a session...")
status, body = request("POST", "/v1/auth/login", {
    "email": email,
    "password": OLD_PASSWORD,
})
expect(status, 200, "Initial login")
session_token = json.loads(body)["token"]
assert session_token, "Login did not return a session token."
print("PASS: Initial session created.")

print("4. Requesting a password reset...")
MAILBOX.unlink(missing_ok=True)
status, body = request("POST", "/v1/auth/forgot-password", {"email": email})
expect(status, 202, "Password reset request")
known_response = body
reset_token = mailbox_token("reset")
print("PASS: Reset link issued.")

print("5. Resetting the password...")
status, _ = request("POST", "/v1/auth/reset-password", {
    "token": reset_token,
    "password": NEW_PASSWORD,
})
expect(status, 200, "Password reset")
print("PASS: Password reset succeeded.")

print("6. Checking that the reset token cannot be reused...")
status, _ = request("POST", "/v1/auth/reset-password", {
    "token": reset_token,
    "password": OLD_PASSWORD,
})
expect(status, 400, "Reset-token replay")
print("PASS: Reused reset token rejected.")

print("7. Checking that the previous session was revoked...")
status, _ = request("GET", "/v1/auth/me", token=session_token)
expect(status, 401, "Old session")
print("PASS: Previous session rejected.")

print("8. Checking old and new passwords...")
status, _ = request("POST", "/v1/auth/login", {
    "email": email,
    "password": OLD_PASSWORD,
})
expect(status, 401, "Old password")
print("PASS: Old password rejected.")

status, _ = request("POST", "/v1/auth/login", {
    "email": email,
    "password": NEW_PASSWORD,
})
expect(status, 200, "New password")
print("PASS: New password accepted.")

print("9. Checking generic responses for unknown email addresses...")
status, body = request("POST", "/v1/auth/forgot-password", {
    "email": "nobody-" + secrets.token_hex(5) + "@example.org",
})
expect(status, 202, "Unknown-email recovery request")
assert body == known_response, "Known and unknown email responses differ."
print("PASS: Unknown email receives the same public response.")

print("10. Testing simultaneous use of the same reset token...")
race_username = "race_" + secrets.token_hex(4)
test_cleanup.add(race_username)
race_email = race_username + "@example.org"

MAILBOX.unlink(missing_ok=True)
status, _ = request("POST", "/v1/auth/register", {
    "username": race_username,
    "email": race_email,
    "password": OLD_PASSWORD,
})
expect(status, 202, "Concurrency-test registration")

race_verify_token = mailbox_token("verify")
status, _ = request("POST", "/v1/auth/verify-email", {
    "token": race_verify_token,
})
expect(status, 200, "Concurrency-test email verification")

MAILBOX.unlink(missing_ok=True)
status, _ = request("POST", "/v1/auth/forgot-password", {
    "email": race_email,
})
expect(status, 202, "Concurrency-test reset request")
race_reset_token = mailbox_token("reset")

barrier = Barrier(2)

def simultaneous_reset(password):
    barrier.wait(timeout=5)
    return request("POST", "/v1/auth/reset-password", {
        "token": race_reset_token,
        "password": password,
    })[0]

with ThreadPoolExecutor(max_workers=2) as executor:
    first = executor.submit(simultaneous_reset, "KatzBoxRacePassword!2026")
    second = executor.submit(simultaneous_reset, "KatzBoxOtherPassword!2026")
    race_statuses = sorted([first.result(), second.result()])

assert race_statuses == [200, 400], (
    "Expected exactly one successful reset and one rejected request; "
    f"received HTTP statuses {race_statuses}"
)
print("PASS: Exactly one concurrent reset succeeded; the other was rejected.")

print("\nALL PASSWORD-RECOVERY TESTS PASSED.")
print("No passwords or session tokens were printed.")
