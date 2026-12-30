#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

suite="${1:-offline}"

usage() {
  cat <<'HELP'
Katz-box regression runner

Usage:
  ./scripts/test-regression.sh [suite]

Suites:
  offline        Formatting, Rust tests, JS/Python/shell syntax, diff checks
  hls            Browser HLS playback and quality regression
  notifications  Two-account notification integration
  integration    HLS plus two-account notification tests
  auth           Email verification and session smoke test
  recovery       Password reset and concurrency smoke test
  security       Origin protection and login rate-limit smoke test
  post-auth      Authenticated posting and session revocation smoke test
  games          Games Platform API lifecycle and access-control tests
  music          Music artist, release, upload and playback integration
  browser        Full Playwright browser regression
  help           Show this help

Integration suites require the existing Katz-box development stack.
The runner never starts another stack or resets Redis rate limits.
HELP
}

require_stack() {
  for entry in "API:http://127.0.0.1:3000/" \
               "Frontend:http://127.0.0.1:5173/"; do
    label="${entry%%:*}"
    url="${entry#*:}"

    if ! curl --silent --show-error --max-time 3 "$url" -o /dev/null; then
      echo "ERROR: $label is not reachable at $url"
      return 1
    fi
  done
}

require_rate_limit_capacity() {
  if ! command -v redis-cli >/dev/null 2>&1 ||
     ! redis-cli ping >/dev/null 2>&1; then
    echo "ERROR: Cannot inspect local Redis rate-limit counters."
    return 1
  fi

  local ip_hash now_ms
  ip_hash="$(python3 -c 'import hashlib; print(hashlib.sha256(b"127.0.0.1").hexdigest())')"
  now_ms="$(python3 -c 'import time; print(time.time_ns() // 1_000_000)')"

  local spec action needed maximum window_ms extra
  local cutoff key used

  for spec in "$@"; do
    IFS=: read -r action needed maximum window_ms extra <<< "$spec"

    if [[ ! "$action" =~ ^[a-z_]+$ ||
          ! "$needed" =~ ^[0-9]+$ ||
          ! "$maximum" =~ ^[0-9]+$ ||
          ! "$window_ms" =~ ^[0-9]+$ ||
          -n "${extra:-}" ]] || (( window_ms == 0 )); then
      echo "ERROR: Invalid rate-limit specification: $spec"
      return 1
    fi

    cutoff=$((now_ms - window_ms))
    key="katzbox:ratelimit:${action}:${ip_hash}:events"

    if ! used="$(redis-cli --raw ZCOUNT "$key" "($cutoff" +inf)"; then
      echo "ERROR: Could not read $action rate-limit counter."
      return 1
    fi

    if [[ ! "$used" =~ ^[0-9]+$ ]]; then
      echo "ERROR: Invalid Redis counter for $action."
      return 1
    fi

    echo "$action: ${used}/${maximum} used; ${needed} needed."

    if (( used + needed > maximum )); then
      echo "ERROR: Not enough $action attempts for this suite."
      return 1
    fi
  done

  echo "Rate-limit capacity is sufficient."
}

run_hls() {
  [[ -f var/multi-audio-test.mp4 ]] || {
    echo "ERROR: HLS test fixture is missing."
    return 1
  }
  node -e "require.resolve('playwright')" >/dev/null
  node tests/hls-playback-test.mjs
}

run_notifications() {
  python3 tests/notifications-two-account.py
}

run_offline() {
  echo "==> Rust formatting"
  cargo fmt --all -- --check

  echo "==> Katz-box API tests"
  CARGO_INCREMENTAL=0 cargo test -p katzbox-api --all-targets

  echo "==> Katz-box core tests"
  CARGO_INCREMENTAL=0 cargo test -p katzbox-core

  echo "==> JavaScript syntax"
  node --check apps/web/app.js
  node --check tests/browser-test.mjs
  node --check tests/hls-playback-test.mjs

  echo "==> Python syntax"
  python3 - <<'PY'
import ast
from pathlib import Path

files = sorted(Path("tests").rglob("*.py"))
files += sorted(Path("scripts").rglob("*.py"))

for path in files:
    ast.parse(path.read_text(), filename=str(path))

print(f"Validated {len(files)} Python files.")
PY

  echo "==> Shell syntax"
  for file in "$0" dev-up.sh scripts/*.sh; do
    if [[ -f "$file" ]]; then
      bash -n "$file"
    fi
  done

  echo "==> Git whitespace validation"
  git diff --check

  echo
  echo "OFFLINE REGRESSION CHECKS PASSED."
}

case "$suite" in
  offline)
    run_offline
    ;;
  hls)
    require_stack
    require_rate_limit_capacity register:1:3:3600000 login:1:5:900000
    run_hls
    ;;
  notifications)
    require_stack
    require_rate_limit_capacity register:2:3:3600000 login:2:5:900000
    run_notifications
    ;;
  integration)
    require_stack
    require_rate_limit_capacity register:3:3:3600000 login:3:5:900000
    run_hls
    run_notifications
    echo
    echo "ALL INTEGRATION REGRESSION CHECKS PASSED."
    ;;
  auth)
    require_stack
    require_rate_limit_capacity register:1:3:3600000 login:2:5:900000
    python3 tests/auth-smoke.py
    ;;
  recovery)
    require_stack
    require_rate_limit_capacity \
      register:2:3:3600000 login:3:5:900000 forgot_password:3:3:3600000
    python3 tests/recovery-smoke.py
    ;;
  security)
    require_stack
    require_rate_limit_capacity register:1:3:3600000 login:5:5:900000
    python3 tests/security-smoke.py
    ;;
  post-auth)
    require_stack
    require_rate_limit_capacity register:1:3:3600000 login:1:5:900000
    python3 tests/post-auth-smoke.py
    ;;
  games)
    require_stack
    require_rate_limit_capacity register:2:3:3600000 login:2:5:900000
    python3 tests/games-api-smoke.py
    ;;
  music)
    require_stack
    require_rate_limit_capacity register:2:3:3600000 login:2:5:900000
    python3 tests/music-api-smoke.py
    ;;
  browser)
    require_stack
    require_rate_limit_capacity \
      register:2:3:3600000 \
      login:5:5:900000 \
      totp_setup:1:5:900000 \
      totp_confirm:1:8:900000 \
      totp_login:2:5:900000 \
      totp_disable:1:5:900000
    node -e "require.resolve('playwright')" >/dev/null
    node tests/browser-test.mjs
    ;;
  help|-h|--help)
    usage
    ;;
  *)
    echo "Unknown suite: $suite"
    usage
    exit 2
    ;;
esac
