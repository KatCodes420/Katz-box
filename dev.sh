#!/usr/bin/env bash
set -Eeuo pipefail

cd "$(dirname "$0")"

PIDS=()

cleanup() {
    echo
    echo "Stopping Katz-box development servers..."
    for pid in "${PIDS[@]}"; do
        kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    echo "Katz-box stopped. PostgreSQL and Redis remain running."
}

trap cleanup EXIT INT TERM

echo "Checking background services..."
sudo systemctl start postgresql redis-server

if ! ss -ltn | grep -q ':8025'; then
    mailpit --smtp 127.0.0.1:1025 --listen 127.0.0.1:8025 &
    PIDS+=("$!")
fi

if ! ss -ltn | grep -q ':3000'; then
    unset KATZBOX_EMAIL_MODE
    cargo run -p katzbox-api --bin katzbox-api &
    PIDS+=("$!")
fi

if ! ss -ltn | grep -q ':5173'; then
    python3 -m http.server 5173 --bind 127.0.0.1 --directory apps/web &
    PIDS+=("$!")
fi

echo
echo "Katz-box development environment started."
echo "Website: http://127.0.0.1:5173"
echo "Mailpit: http://127.0.0.1:8025"
echo "API:     http://127.0.0.1:3000/health"
echo
echo "Keep this terminal open. Press Ctrl+C to stop."

wait
