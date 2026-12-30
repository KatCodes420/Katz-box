#!/usr/bin/env python3

import argparse
import ipaddress
import os
import socket
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit


class SecureHandler(SimpleHTTPRequestHandler):

    def get_api_authority(self):
        raw = self.headers.get("Host", "")

        try:
            parsed = urlsplit("//" + raw)
            hostname = parsed.hostname
            port = parsed.port
        except ValueError:
            hostname = None
            port = None

        if not hostname or port not in (None, self.server.server_port):
            return "127.0.0.1"

        hostname = hostname.lower()

        allowed = hostname in {
            "localhost",
            socket.gethostname().lower(),
        }

        try:
            address = ipaddress.ip_address(hostname)
            allowed = address.is_loopback or (
                os.environ.get("KATZBOX_LAN") == "1"
                and address.is_private
            )
        except ValueError:
            pass

        if not allowed:
            return "127.0.0.1"

        return f"[{hostname}]" if ":" in hostname else hostname

    def end_headers(self):
        authority = self.get_api_authority()

        api = f"http://{authority}:3000"
        websocket = f"ws://{authority}:3000"

        policy = "; ".join([
            "default-src 'self'",
            "base-uri 'self'",
            "object-src 'none'",
            "frame-ancestors 'none'",
            "frame-src http://games.localhost:5180",
            "form-action 'self'",
            "script-src 'self' https://cdn.jsdelivr.net",
            "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com",
            "font-src 'self' data: https://fonts.gstatic.com",
            f"img-src 'self' data: blob: https: {api}",
            f"connect-src 'self' {api} {websocket} https://api.betterttv.net",
            f"media-src 'self' blob: {api}",
            "worker-src 'self' blob:",
        ])

        headers = [
            ("Content-Security-Policy", policy),
            ("X-Content-Type-Options", "nosniff"),
            ("X-Frame-Options", "DENY"),
            ("Referrer-Policy", "strict-origin-when-cross-origin"),
            ("Permissions-Policy",
             "camera=(), microphone=(), geolocation=()"),
            ("X-Permitted-Cross-Domain-Policies", "none"),
        ]

        for name, value in headers:
            self.send_header(name, value)

        super().end_headers()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=5173)
    parser.add_argument("--directory", required=True)
    args = parser.parse_args()

    handler = lambda *a, **kw: SecureHandler(
        *a, directory=args.directory, **kw
    )

    server = ThreadingHTTPServer((args.bind, args.port), handler)
    server.daemon_threads = True

    print(f"Katz-box secure frontend listening on {args.bind}:{args.port}")
    print("Content Security Policy and browser security headers enabled.")

    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nFrontend server stopping.")
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
