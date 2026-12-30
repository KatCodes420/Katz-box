import atexit
import os
import re
import subprocess
import sys
import urllib.parse
from pathlib import Path


_ALLOWED = re.compile(
    r"(?:kb[0-9a-f]{10}|recovery_[0-9a-f]{8}|"
    r"race_[0-9a-f]{8}|sec[0-9a-f]{12}|post[0-9a-f]{10}|"
    r"gameqa_[0-9a-f]{8}|musicqa_[0-9a-f]{8})"
)


class TestAccountCleanup:
    def __init__(self):
        self.usernames = set()
        atexit.register(self.cleanup)

    def add(self, username):
        if not _ALLOWED.fullmatch(username):
            raise ValueError(f"Refusing unexpected test username: {username}")
        self.usernames.add(username)

    def cleanup(self):
        if not self.usernames:
            return

        try:
            values = {}
            for line in Path(".env").read_text().splitlines():
                line = line.strip()
                if line and not line.startswith("#") and "=" in line:
                    key, value = line.split("=", 1)
                    values[key.strip()] = value.strip().strip("'\"")

            parsed = urllib.parse.urlsplit(values["DATABASE_URL"])
            env = os.environ.copy()
            env.update({
                "PGHOST": parsed.hostname or "127.0.0.1",
                "PGPORT": str(parsed.port or 5432),
                "PGUSER": urllib.parse.unquote(parsed.username or ""),
                "PGPASSWORD": urllib.parse.unquote(parsed.password or ""),
                "PGDATABASE": parsed.path.lstrip("/"),
            })

            query = urllib.parse.parse_qs(parsed.query)
            if "sslmode" in query:
                env["PGSSLMODE"] = query["sslmode"][0]

            names = sorted(self.usernames)
            quoted = ", ".join(f"'{name}'" for name in names)
            sql = (
                f"DELETE FROM users WHERE username IN ({quoted}) "
                "RETURNING username;"
            )

            result = subprocess.run(
                ["psql", "-X", "-q", "-A", "-t",
                 "-v", "ON_ERROR_STOP=1", "-c", sql],
                env=env, capture_output=True, text=True
            )

            if result.returncode:
                raise RuntimeError(result.stderr.strip())

            removed = result.stdout.splitlines()
            print(
                "Test-account cleanup:",
                ", ".join(removed) if removed else "no matching accounts found"
            )
        except Exception as error:
            print(f"WARNING: Test-account cleanup failed: {error}",
                  file=sys.stderr)
            sys.stdout.flush()
            sys.stderr.flush()
            os._exit(1)
