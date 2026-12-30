#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

if [[ -f "$ROOT/.env" ]]; then
    set -a
    source "$ROOT/.env"
    set +a
fi


if [[ "${KATZBOX_LAN:-0}" == "1" ]]; then
    WEB_BIND="${KATZBOX_WEB_BIND:-0.0.0.0}"
    KATZBOX_API_BIND="${KATZBOX_API_BIND:-0.0.0.0:3000}"
    export KATZBOX_API_BIND
    echo "LAN mode enabled: bind only on a trusted private network."
else
    WEB_BIND="${KATZBOX_WEB_BIND:-127.0.0.1}"
    KATZBOX_API_BIND="${KATZBOX_API_BIND:-127.0.0.1:3000}"
    export KATZBOX_API_BIND
fi

MEDIAMTX_BIN="${MEDIAMTX_BIN:-$HOME/.local/bin/mediamtx}"
if [[ ! -x "$MEDIAMTX_BIN" ]]; then
    echo "MediaMTX binary not found: $MEDIAMTX_BIN"
    exit 1
fi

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

echo "Starting MediaMTX..."
"$MEDIAMTX_BIN" config/mediamtx.yml > var/log/mediamtx.log 2>&1 &
MEDIAMTX_PID="$!"
PIDS+=("$MEDIAMTX_PID")

echo "Starting music worker..."
./target/debug/music-worker > var/log/music-worker.log 2>&1 &
PIDS+=("$!")

echo "Starting video worker..."
./target/debug/video-worker > var/log/video-worker.log 2>&1 &
PIDS+=("$!")

echo "Starting recording reconciler..."
KATZBOX_MEDIAMTX_PID="$MEDIAMTX_PID" \
    python3 "$ROOT/scripts/mediamtx-recording-reconcile.py" \
    > var/log/recording-reconcile.log 2>&1 &
PIDS+=("$!")

echo "Starting web frontend..."
python3 "$ROOT/scripts/secure-dev-server.py" --port 5173 --bind "$WEB_BIND" \
    --directory "$ROOT/apps/web" > var/log/web.log 2>&1 &
PIDS+=("$!")

echo "Starting isolated browser-game host..."
export KATZBOX_GAME_PARENT_ORIGIN="${KATZBOX_GAME_PARENT_ORIGIN:-http://127.0.0.1:5173}"
python3 "$ROOT/scripts/secure-game-server.py" --port 5180 \
    --bind "${KATZBOX_GAME_BIND:-127.0.0.1}" \
    --directory "$ROOT/var/games-public" > var/log/game-server.log 2>&1 &
PIDS+=("$!")

sleep 2

echo
echo "Katz-box development environment started."
if [[ "$WEB_BIND" == "0.0.0.0" ]]; then
    echo "Website: http://<computer-LAN-IP>:5173"
    echo "API:     http://<computer-LAN-IP>:3000/health"
else
    echo "Website: http://127.0.0.1:5173"
    echo "API:     http://127.0.0.1:3000/health"
fi
echo
echo "Combined service logs (Ctrl+C stops everything):"
echo

tail -n 20 -F \
    var/log/api.log \
    var/log/mediamtx.log \
    var/log/music-worker.log \
    var/log/video-worker.log \
    var/log/recording-reconcile.log \
    var/log/web.log \
    var/log/game-server.log &
TAIL_PID=$!

wait "$TAIL_PID"
