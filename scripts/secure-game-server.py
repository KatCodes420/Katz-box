#!/usr/bin/env python3
import argparse
import ipaddress
import mimetypes
import os
import re
import socket
import stat
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

mimetypes.add_type("application/wasm", ".wasm")
mimetypes.add_type("application/javascript", ".mjs")


def valid_origin(value):
    parsed = urlsplit(value)
    if (
        parsed.scheme not in ("http", "https")
        or not parsed.hostname
        or parsed.username
        or parsed.password
        or parsed.path not in ("", "/")
        or parsed.query
        or parsed.fragment
    ):
        raise ValueError("Invalid parent origin.")
    return f"{parsed.scheme}://{parsed.netloc}"


class GameHandler(BaseHTTPRequestHandler):
    server_version = "KatzBoxGameHost"

    def send_headers(self, status, content_type=None, length=None):
        self.send_response(status)
        if content_type:
            self.send_header("Content-Type", content_type)
        if length is not None:
            self.send_header("Content-Length", str(length))

        policy = "; ".join([
            "default-src 'none'",
            "base-uri 'none'",
            "object-src 'none'",
            f"frame-ancestors {self.server.parent_origin}",
            "form-action 'none'",
            "sandbox allow-scripts allow-pointer-lock",
            "script-src 'self' 'wasm-unsafe-eval'",
            "style-src 'self' 'unsafe-inline'",
            "img-src 'self' data: blob:",
            "font-src 'self' data:",
            "media-src 'self' data: blob:",
            "connect-src 'self'",
            "worker-src 'self' blob:",
            "frame-src 'none'",
        ])

        self.send_header("Content-Security-Policy", policy)
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header(
            "Permissions-Policy",
            "camera=(), microphone=(), geolocation=(), payment=(), usb=()"
        )
        self.send_header("Cache-Control", "no-store")
        self.end_headers()

    def resolve_game_file(self):
        try:
            host = urlsplit("//" + self.headers.get("Host", ""))
            if host.hostname != "games.localhost" or host.port != 5180:
                return None

            decoded = unquote(urlsplit(self.path).path)
        except (ValueError, UnicodeError):
            return None

        parts = decoded.split("/")
        if len(parts) < 5 or parts[0] != "" or parts[1] != "g":
            return None

        if not parts[2].isdigit() or not parts[3].isdigit():
            return None

        relative = parts[4:]
        for part in relative:
            if (
                part in ("", ".", "..")
                or part.startswith(".")
                or "\\" in part
                or ":" in part
                or "\x00" in part
                or any(ord(c) < 32 for c in part)
            ):
                return None

        game_dir = self.server.root / parts[2]
        build_dir = game_dir / parts[3]

        try:
            for directory in (game_dir, build_dir):
                info = directory.lstat()
                if not stat.S_ISDIR(info.st_mode):
                    return None

            marker = build_dir / ".published"
            marker_info = marker.lstat()
            if not stat.S_ISREG(marker_info.st_mode):
                return None

            marker_value = marker.read_text().strip()
            if not re.fullmatch(r"[0-9a-f]{64}", marker_value):
                return None

            current = build_dir

            for index, part in enumerate(relative):
                current = current / part
                info = current.lstat()

                if stat.S_ISLNK(info.st_mode):
                    return None

                if index < len(relative) - 1:
                    if not stat.S_ISDIR(info.st_mode):
                        return None
                elif not stat.S_ISREG(info.st_mode):
                    return None

            if not current.resolve().is_relative_to(self.server.root):
                return None

            return current
        except (OSError, ValueError):
            return None

    def serve_file(self, send_body):
        if self.command not in ("GET", "HEAD"):
            self.send_headers(405, length=0)
            return

        path = self.resolve_game_file()
        if path is None:
            self.send_headers(404, "text/plain; charset=utf-8", 9)
            if send_body:
                self.wfile.write(b"Not found")
            return

        try:
            flags = os.O_RDONLY
            if hasattr(os, "O_NOFOLLOW"):
                flags |= os.O_NOFOLLOW

            fd = os.open(path, flags)
            info = os.fstat(fd)

            if not stat.S_ISREG(info.st_mode):
                os.close(fd)
                raise OSError("Not a regular file")

            content_type = mimetypes.guess_type(path.name)[0]
            self.send_headers(
                200,
                content_type or "application/octet-stream",
                info.st_size
            )

            if send_body:
                with os.fdopen(fd, "rb") as file:
                    while True:
                        chunk = file.read(128 * 1024)
                        if not chunk:
                            break
                        self.wfile.write(chunk)
            else:
                os.close(fd)

        except OSError:
            self.send_headers(404, "text/plain; charset=utf-8", 9)
            if send_body:
                self.wfile.write(b"Not found")

    def do_GET(self):
        self.serve_file(True)

    def do_HEAD(self):
        self.serve_file(False)

    def log_message(self, fmt, *args):
        print("game-host:", fmt % args, flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=5180)
    parser.add_argument("--directory", required=True)
    args = parser.parse_args()

    root = Path(args.directory).resolve()
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    os.chmod(root, 0o700)

    parent = valid_origin(os.environ.get(
        "KATZBOX_GAME_PARENT_ORIGIN",
        "http://127.0.0.1:5173"
    ))

    server = ThreadingHTTPServer((args.bind, args.port), GameHandler)
    server.daemon_threads = True
    server.root = root
    server.parent_origin = parent

    print(
        f"Isolated game host listening on {args.bind}:{args.port}",
        flush=True
    )

    try:
        server.serve_forever()
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
