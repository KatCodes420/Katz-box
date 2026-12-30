#!/usr/bin/env bash
set -Eeuo pipefail

raw_path="${MTX_PATH:-}"

# Only the original broadcast starts a transcoder.
# Rendition paths must never start another transcoder.
if [[ ! "$raw_path" =~ ^live/([0-9]+)$ ]]; then
    exit 0
fi

broadcast_id="${BASH_REMATCH[1]}"
: "${KATZBOX_MEDIAMTX_TRANSCODER_SECRET:?Missing transcoder secret}"

secret="$KATZBOX_MEDIAMTX_TRANSCODER_SECRET"

exec ffmpeg -hide_banner -loglevel warning \
  -rtsp_transport tcp \
  -i "rtsp://katzbox-transcoder:${secret}@127.0.0.1:8554/live/${broadcast_id}" \
  -map 0:v:0 -map '0:a?' \
  -vf "scale=854:480:force_original_aspect_ratio=decrease,pad=854:480:(ow-iw)/2:(oh-ih)/2" \
  -c:v h264_nvenc -preset p4 -tune ll \
  -rc:v cbr -b:v 1000k -maxrate:v 1200k -bufsize:v 2000k \
  -g 60 -keyint_min 60 \
  -c:a aac -b:a 96k -ar 48000 \
  -f flv \
  "rtmp://127.0.0.1:1935/live/${broadcast_id}/480p?user=katzbox-transcoder&pass=${secret}"
