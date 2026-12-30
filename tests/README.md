# Katz-box Regression Tests

Run commands from the repository root.

## Prerequisites

- Katz-box development stack running for integration suites.
- PostgreSQL and Redis available.
- Rust toolchain and Cargo.
- Node.js and Playwright installed.
- Python 3 and `redis-cli`.
- The HLS fixture `var/multi-audio-test.mp4` for HLS tests.

The runner never starts another application stack.

## Available suites

| Command | Coverage |
|---|---|
| `./scripts/test-regression.sh offline` | Rust tests, formatting, JS/Python/shell syntax, Git diff checks |
| `./scripts/test-regression.sh auth` | Email verification and sessions |
| `./scripts/test-regression.sh recovery` | Password reset, token replay and concurrent reset |
| `./scripts/test-regression.sh security` | Origin protection and login rate limiting |
| `./scripts/test-regression.sh post-auth` | Authenticated publishing and session revocation |
| `./scripts/test-regression.sh notifications` | Two-account notification integration |
| `./scripts/test-regression.sh hls` | Uploaded-video HLS browser regression |
| `./scripts/test-regression.sh integration` | HLS plus two-account notifications |
| `./scripts/test-regression.sh browser` | Responsive browser, TOTP, social interactions and session tests |

## Rate-limit protection

Account-creating suites inspect the local Redis counters before starting.

The preflight uses the same sliding-window durations and limits as the API.
It refuses to start when there is insufficient capacity.

It only reads Redis. It never resets or modifies rate-limit counters.
Wait for the relevant window to expire or reset only the local development
test client's keys manually when appropriate.

## Temporary test data

- Authentication and post-auth smoke tests use `tests/test_account_cleanup.py`.
- Browser tests use `tests/cleanup-test-account.py`.
- HLS tests use `tests/cleanup-hls-test.py`.
- Two-account notification tests delete their temporary accounts and related data.

Cleanup failures cause a non-zero test result.

## Manual notification smoke test

`python3 tests/notifications-smoke.py` uses an existing verified account
and marks its notifications as read. Use a disposable test account, not
a personal account with notifications that should remain unread.

## Excluded tests

Live RTMP/OBS ingest and livestream reliability tests are intentionally
not part of this runner. They require a separate manual/live test plan.
