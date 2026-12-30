#!/usr/bin/env python3
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

path = os.environ.get("MTX_PATH", "")
match = re.fullmatch(r"live/([0-9]+)", path)
if not match:
    sys.exit("Recording hook received an invalid MediaMTX path.")

segment_path = os.environ.get("MTX_SEGMENT_PATH", "")
if not segment_path:
    sys.exit("MediaMTX did not provide MTX_SEGMENT_PATH.")

try:
    duration_seconds = float(os.environ["MTX_SEGMENT_DURATION"])
except (KeyError, ValueError):
    sys.exit("MediaMTX did not provide a valid recording duration.")

secret = os.environ.get("KATZBOX_MEDIAMTX_HOOK_SECRET", "")
if not secret:
    sys.exit("Missing lifecycle hook secret.")

payload = json.dumps({
    "path": path,
    "segment_path": os.path.realpath(segment_path),
    "duration_seconds": duration_seconds,
}).encode("utf-8")

request = urllib.request.Request(
    "http://127.0.0.1:3000/v1/internal/mediamtx/recording",
    data=payload,
    headers={
        "Authorization": "Bearer " + secret,
        "Content-Type": "application/json",
    },
    method="POST",
)

for attempt, delay in enumerate((0, 2, 5, 10), start=1):
    if delay:
        time.sleep(delay)

    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            if response.status != 204:
                sys.exit("Replay registration returned HTTP " + str(response.status))
        sys.exit(0)
    except urllib.error.HTTPError as error:
        retryable = error.code in (408, 425, 429, 500, 502, 503, 504)
        if not retryable or attempt == 4:
            sys.exit("Replay registration failed with HTTP " + str(error.code))
    except (urllib.error.URLError, TimeoutError, OSError) as error:
        if attempt == 4:
            sys.exit("Replay registration request failed: " + str(error))
