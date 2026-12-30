#!/usr/bin/env python3
import argparse
import hashlib
import json
import os
import shutil
import stat
import tempfile
import zipfile
from pathlib import Path

MAX_ENTRIES = 10000
MAX_FILE = 256 * 1024 * 1024
MAX_TOTAL = 1024 * 1024 * 1024
MAX_RATIO = 200


def fail(message):
    raise ValueError(message)


def safe_parts(name):
    if not name or "\\" in name or "\x00" in name:
        fail("Invalid archive path.")

    if name.startswith("/") or ":" in name:
        fail("Absolute paths are not allowed.")

    raw = name.rstrip("/").split("/")
    if not raw or any(
        part in ("", ".", "..")
        or part.startswith(".")
        or len(part) > 255
        or any(ord(c) < 32 for c in part)
        for part in raw
    ):
        fail("Unsafe archive path.")

    if len(name) > 1024:
        fail("Archive path is too long.")

    return raw


def extract(archive, destination):
    with zipfile.ZipFile(archive) as source:
        entries = source.infolist()

        if not entries or len(entries) > MAX_ENTRIES:
            fail("Archive has an invalid number of entries.")

        seen = set()
        total = 0
        has_index = False

        for info in entries:
            parts = safe_parts(info.filename)
            key = "/".join(parts).casefold()

            if key in seen:
                fail("Archive contains duplicate paths.")
            seen.add(key)

            mode = (info.external_attr >> 16) & 0xFFFF
            kind = stat.S_IFMT(mode)

            if kind not in (0, stat.S_IFREG, stat.S_IFDIR):
                fail("Archive contains a link or special file.")

            if info.flag_bits & 1:
                fail("Encrypted archives are not supported.")

            if info.file_size < 0 or info.file_size > MAX_FILE:
                fail("An archive entry exceeds the file-size limit.")

            if info.is_dir():
                if kind not in (0, stat.S_IFDIR) or info.file_size:
                    fail("Invalid directory entry.")
            elif kind == stat.S_IFDIR:
                fail("Invalid file entry.")

            total += info.file_size
            if total > MAX_TOTAL:
                fail("Expanded archive exceeds the 1 GB limit.")

            if info.file_size:
                if not info.compress_size:
                    fail("Invalid compressed file.")
                if info.file_size / info.compress_size > MAX_RATIO:
                    fail("Archive compression ratio is too high.")

            if parts == ["index.html"] and not info.is_dir():
                has_index = True

        if not has_index:
            fail("Browser build must contain a root-level index.html.")

        destination.mkdir(mode=0o700, parents=True, exist_ok=True)

        for info in entries:
            parts = safe_parts(info.filename)
            target = destination.joinpath(*parts)

            if info.is_dir():
                target.mkdir(mode=0o700, parents=True, exist_ok=True)
                continue

            target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)

            flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
            if hasattr(os, "O_NOFOLLOW"):
                flags |= os.O_NOFOLLOW

            fd = os.open(target, flags, 0o600)
            try:
                with os.fdopen(fd, "wb") as output:
                    with source.open(info, "r") as input_file:
                        copied = 0
                        while True:
                            chunk = input_file.read(128 * 1024)
                            if not chunk:
                                break
                            copied += len(chunk)
                            if copied > info.file_size or copied > MAX_FILE:
                                fail("Archive entry exceeded its declared size.")
                            output.write(chunk)

                        if copied != info.file_size:
                            fail("Archive entry size mismatch.")
            except Exception:
                target.unlink(missing_ok=True)
                raise

    if not (destination / "index.html").is_file():
        fail("Browser entry point is missing after extraction.")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--archive", required=True, type=Path)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--game-id", required=True, type=int)
    parser.add_argument("--build-id", required=True, type=int)
    parser.add_argument("--expected-sha256", required=True)
    args = parser.parse_args()

    if args.game_id <= 0 or args.build_id <= 0:
        fail("Invalid game or build ID.")

    archive = args.archive.resolve(strict=True)
    if not archive.is_file():
        fail("Archive file is unavailable.")

    digest = hashlib.sha256()
    with archive.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(chunk)
    archive_hash = digest.hexdigest()
    if archive_hash != args.expected_sha256:
        fail("Archive checksum does not match the registered game build.")


    root = args.root.resolve()
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    os.chmod(root, 0o700)

    game_dir = root / str(args.game_id)
    game_dir.mkdir(mode=0o700, exist_ok=True)

    if game_dir.is_symlink():
        fail("Invalid game directory.")

    destination = game_dir / str(args.build_id)
    marker = destination / ".katzbox-build.json"

    if destination.exists():
        if destination.is_symlink() or not marker.is_file():
            fail("Build destination already exists.")
        data = json.loads(marker.read_text())
        if data.get("sha256") == archive_hash and (destination / "index.html").is_file():
            print("Already published.")
            return
        fail("An existing published build has different contents.")

    staging = Path(tempfile.mkdtemp(prefix=".publish-", dir=game_dir))
    os.chmod(staging, 0o700)

    try:
        extract(archive, staging)

        staging_marker = staging / ".katzbox-build.json"
        staging_marker.write_text(json.dumps({
            "game_id": args.game_id,
            "build_id": args.build_id,
            "sha256": archive_hash
        }))
        os.chmod(staging_marker, 0o600)

        os.rename(staging, destination)
        print("Browser build published.")
    except Exception:
        shutil.rmtree(staging, ignore_errors=True)
        raise


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"Game publication failed: {exc}")
        raise SystemExit(1)
