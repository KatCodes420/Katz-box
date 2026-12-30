#!/usr/bin/env python3
import json
import math
import os
import re
import subprocess
import time
from datetime import datetime, timezone
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

API_URL = "http://127.0.0.1:3000/v1/internal/mediamtx/recording"
MIN_AGE = 120
RETRY_AFTER = 300
INTERVAL = 60
MAX_PER_CYCLE = 5
last_attempt = {}


def media_mtx_has_file(path, pid):
    try:
        target = path.stat()
    except OSError:
        return True

    fd_dir = Path(f"/proc/{pid}/fd")
    try:
        descriptors = list(fd_dir.iterdir())
    except FileNotFoundError:
        return False
    except OSError:
        return True

    for fd in descriptors:
        try:
            opened = fd.stat()
        except FileNotFoundError:
            continue
        except PermissionError:
            return True
        except OSError:
            continue

        if (opened.st_dev, opened.st_ino) == (target.st_dev, target.st_ino):
            return True

    return False


def recording_duration(path):
    result = subprocess.run(
        [
            "ffprobe", "-v", "error",
            "-protocol_whitelist", "file",
            "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
            str(path),
        ],
        capture_output=True,
        text=True,
        timeout=65,
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError("ffprobe could not inspect the segment")

    duration = float(result.stdout.strip())
    if not math.isfinite(duration) or not 0 < duration <= 7200:
        raise ValueError("segment duration is outside the supported range")
    return duration


def submit_segment(path, broadcast_id, secret):
    duration = recording_duration(path)
    payload = json.dumps({
        "path": f"live/{broadcast_id}",
        "segment_path": str(path),
        "duration_seconds": duration,
    }).encode("utf-8")

    request = Request(
        API_URL,
        data=payload,
        headers={
            "Authorization": "Bearer " + secret,
            "Content-Type": "application/json",
        },
        method="POST",
    )

    with urlopen(request, timeout=120) as response:
        if response.status != 204:
            raise RuntimeError(f"registration returned HTTP {response.status}")


def scan_once(root, pid, secret):
    base = root / "live-recordings" / "live"
    try:
        base_real = base.resolve(strict=True)
    except FileNotFoundError:
        return

    if base_real != base:
        print("Recording directory resolves outside its expected location.", flush=True)
        return

    now = time.time()
    attempted = 0

    for directory in sorted(base_real.iterdir()):
        if directory.is_symlink() or not directory.is_dir():
            continue
        if not re.fullmatch(r"[0-9]+", directory.name):
            continue

        try:
            broadcast_dir = directory.resolve(strict=True)
        except OSError:
            continue
        if broadcast_dir.parent != base_real:
            continue

        for path in sorted(broadcast_dir.iterdir()):
            if path.is_symlink() or not path.is_file():
                continue
            if not path.name.lower().endswith(".mp4") or not re.fullmatch(r"[A-Za-z0-9_.-]+", path.name[:-4]):
                continue

            key = str(path)
            if now - last_attempt.get(key, 0) < RETRY_AFTER:
                continue

            try:
                metadata = path.stat()
                if metadata.st_size == 0 or now - metadata.st_mtime < MIN_AGE:
                    continue
                if path.resolve(strict=True).parent != broadcast_dir:
                    continue
            except OSError:
                continue

            if media_mtx_has_file(path, pid):
                continue

            last_attempt[key] = now
            try:
                submit_segment(path, directory.name, secret)
                print(
                    f"Recovered recording segment for broadcast {directory.name}: {path.name}",
                    flush=True,
                )
            except HTTPError as error:
                print(
                    f"Recording reconciliation HTTP {error.code} for {path.name}",
                    flush=True,
                )
            except Exception as error:
                print(
                    f"Recording reconciliation failed for {path.name}: {error}",
                    flush=True,
                )

            attempted += 1
            if attempted >= MAX_PER_CYCLE:
                return


def write_health(status, error=None):
    health_path = Path("var/log/recording-reconcile-health.json")
    health_path.parent.mkdir(parents=True, exist_ok=True)

    report = {
        "updated_at": datetime.now(timezone.utc).isoformat(),
        "status": status,
        "pid": os.getpid(),
        "error": error,
    }

    temporary = health_path.with_suffix(".json.tmp")
    fd = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as handle:
        json.dump(report, handle)
        handle.write("\\n")
    os.replace(temporary, health_path)


def main():
    secret = os.environ.get("KATZBOX_MEDIAMTX_HOOK_SECRET", "")
    pid_text = os.environ.get("KATZBOX_MEDIAMTX_PID", "")

    if not secret or not pid_text.isdigit() or int(pid_text) <= 1:
        raise SystemExit("Recording reconciler requires its secret and MediaMTX PID.")

    pid = int(pid_text)
    root = Path(
        os.environ.get("VIDEO_STORAGE_DIR", "var/video-private")
    ).expanduser().resolve(strict=True)

    print("Livestream recording reconciler started.", flush=True)

    while True:
        try:
            scan_once(root, pid, secret)
            write_health("ok")
        except Exception as error:
            message = str(error)[:500]
            print(f"Recording reconciliation scan failed: {message}", flush=True)
            try:
                write_health("error", message)
            except Exception as health_error:
                print(f"Could not write reconciler health: {health_error}", flush=True)
        time.sleep(INTERVAL)


if __name__ == "__main__":
    main()
