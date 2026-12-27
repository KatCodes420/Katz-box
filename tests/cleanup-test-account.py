import os
import re
import subprocess
import sys
import urllib.parse
from pathlib import Path

if len(sys.argv) < 2:
    raise SystemExit("Supply at least one temporary test username.")

usernames = sys.argv[1:]
if any(not re.fullmatch(r"kbtest[0-9]+", name) for name in usernames):
    raise SystemExit("Refusing cleanup: unexpected temporary username format.")

values = {}
for line in Path(".env").read_text().splitlines():
    line = line.strip()
    if line and not line.startswith("#") and "=" in line:
        key, value = line.split("=", 1)
        values[key.strip()] = value.strip().strip("'").strip('"')

parsed = urllib.parse.urlsplit(values["DATABASE_URL"])
env = os.environ.copy()
env.update({
    "PGHOST": parsed.hostname or "127.0.0.1",
    "PGPORT": str(parsed.port or 5432),
    "PGUSER": urllib.parse.unquote(parsed.username or ""),
    "PGPASSWORD": urllib.parse.unquote(parsed.password or ""),
    "PGDATABASE": parsed.path.lstrip("/"),
})

quoted = ", ".join("'" + name + "'" for name in usernames)
result = subprocess.run(
    ["psql", "-X", "-q", "-v", "ON_ERROR_STOP=1", "-c",
     f"DELETE FROM users WHERE username IN ({quoted});"],
    env=env, capture_output=True, text=True
)
if result.returncode:
    print("Temporary account cleanup failed:", result.stderr.strip(), file=sys.stderr)
    raise SystemExit(result.returncode)

print("Temporary browser-test accounts and cascading data cleaned up.")
