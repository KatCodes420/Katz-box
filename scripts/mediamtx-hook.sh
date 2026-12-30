#!/usr/bin/env bash
set -euo pipefail

event="${1:?Expected ready or ended}"
raw_path="${MTX_PATH:-}"

case "$event" in
  ready|ended) ;;
  *) echo "Invalid MediaMTX event" >&2; exit 2 ;;
esac

# MediaMTX includes the stream key as the final path component.
if [[ "$raw_path" =~ ^live/([0-9]+)/480p$ ]]; then
    # Rendition lifecycle must not change the parent broadcast status.
    exit 0
elif [[ "$raw_path" =~ ^live/([0-9]+)$ ]]; then
    path="live/${BASH_REMATCH[1]}"
else
    echo "Invalid MediaMTX path" >&2
    exit 2
fi

: "${KATZBOX_MEDIAMTX_HOOK_SECRET:?Missing lifecycle secret}"

curl --fail --silent --show-error --max-time 5 \
  -X POST http://127.0.0.1:3000/v1/internal/mediamtx/lifecycle \
  -H "Authorization: Bearer ${KATZBOX_MEDIAMTX_HOOK_SECRET}" \
  -H "Content-Type: application/json" \
  --data "{\"event\":\"${event}\",\"path\":\"${path}\"}"
