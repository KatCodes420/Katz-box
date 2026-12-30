#!/usr/bin/env bash
set -Eeuo pipefail

raw_path="${MTX_PATH:-}"

# Only the original stream starts the transcoder.
if [[ ! "$raw_path" =~ ^live/([0-9]+)$ ]]; then
    exit 0
fi

./scripts/mediamtx-hook.sh ready
exec ./scripts/mediamtx-transcode.sh
