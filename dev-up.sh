#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

mkdir -p var/log
PIDS=()
TAIL_PID=""

stop_all() {
    trap - INT TERM EXIT
    echo
    echo "Stopping Katz-box development services..."
    if [[ -n "$TAIL_PID" ]]; then
        kill "$TAIL_PID" 2>/dev/null || true
    fi
    for pid in "${PIDS[@]}"; do
        kill "$pid" 2>/dev/null || true
    done
    for pid in "${PIDS[@]}"; do
        wait "$pid" 2>/dev/null || true
    done
    echo "All development services stopped."
}

trap stop_all INT TERM EXIT

echo "Building Katz-box API and workers..."
cargo build -p katzbox-api --bins

echo "Starting API..."
./target/debug/katzbox-api > var/log/api.log 2>&1 &
PIDS+=("$!")

echo "Starting music worker..."
./target/debug/music-worker > var/log/music-worker.log 2>&1 &
PIDS+=("$!")

echo "Starting video worker..."
./target/debug/video-worker > var/log/video-worker.log 2>&1 &
PIDS+=("$!")

echo "Starting web frontend..."
python3 -m http.server 5173 --bind 127.0.0.1 \
    --directory apps/web > var/log/web.log 2>&1 &
PIDS+=("$!")

sleep 2

echo
echo "Katz-box development environment started."
echo "Website: http://127.0.0.1:5173"
echo "API:     http://127.0.0.1:3000/health"
echo
echo "Combined service logs (Ctrl+C stops everything):"
echo

tail -n 20 -F \
    var/log/api.log \
    var/log/music-worker.log \
    var/log/video-worker.log \
    var/log/web.log &
TAIL_PID=$!

wait "$TAIL_PID"
