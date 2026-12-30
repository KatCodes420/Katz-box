#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BACKUP_DIR="$HOME/katz-box-backups/postgres"
SECONDARY_POSTGRES="$HOME/katz-box-backups/secondary-copy/postgres"
GPG_RECIPIENT="17C2DFFBC60B35C0F6DDC08CE5E19D3130074657"
RETENTION_MINUTES=43200

cd "$ROOT"

set -a
source "$ROOT/.env"
set +a

: "${DATABASE_URL:?DATABASE_URL is missing from .env}"

for cmd in pg_dump psql gpg flock sha256sum; do
    command -v "$cmd" >/dev/null || {
        echo "ERROR: Missing required command: $cmd"
        exit 1
    }
done

mkdir -p "$BACKUP_DIR"
chmod 700 "$BACKUP_DIR"

exec 9>"$BACKUP_DIR/.backup.lock"
flock -n 9 || {
    echo "Another backup is already running."
    exit 0
}

gpg --list-keys "$GPG_RECIPIENT" >/dev/null 2>&1 || {
    echo "ERROR: Backup encryption public key is unavailable."
    exit 1
}

DB_NAME="$(psql "$DATABASE_URL" -X -qAt -v ON_ERROR_STOP=1 \
    -c 'SELECT current_database();')"

STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
TMP="$BACKUP_DIR/.partial-$STAMP-$$.gpg"
FINAL="$BACKUP_DIR/katzbox-db-$STAMP.dump.gpg"

cleanup() {
    rm -f "$TMP"
}
trap cleanup EXIT

echo "Starting encrypted backup of database: $DB_NAME"

# Stream PostgreSQL directly into GPG. No plaintext dump is saved.
pg_dump --format=custom --no-owner --no-acl "$DATABASE_URL" |
    gpg --batch --yes --trust-model always \
        --recipient "$GPG_RECIPIENT" \
        --output "$TMP" \
        --encrypt

if [[ ! -s "$TMP" ]]; then
    echo "ERROR: Backup file is empty."
    exit 1
fi

# Encryption success and a non-empty output validate backup creation.
# Do not use gpg --list-packets here: it attempts private-key decryption
# and would require an interactive passphrase during unattended backups.
if [[ $(stat -c%s "$TMP") -lt 1024 ]]; then
    echo "ERROR: Encrypted backup is unexpectedly small."
    exit 1
fi

chmod 600 "$TMP"
mv "$TMP" "$FINAL"
trap - EXIT

sha256sum "$FINAL" > "$FINAL.sha256"
chmod 600 "$FINAL.sha256"

# Keep a convenient local duplicate for this development simulation.
mkdir -p "$SECONDARY_POSTGRES"
chmod 700 "$SECONDARY_POSTGRES"
cp -p "$FINAL" "$FINAL.sha256" "$SECONDARY_POSTGRES/"
chmod 600 "$SECONDARY_POSTGRES/$(basename "$FINAL")" "$SECONDARY_POSTGRES/$(basename "$FINAL").sha256"

echo "Local secondary copy updated: $SECONDARY_POSTGRES"

echo "Backup created: $FINAL"
echo "Size: $(du -h "$FINAL" | cut -f1)"
echo "SHA-256 checksum created."

# Retain the latest 30 days of database backups.
find "$BACKUP_DIR" -maxdepth 1 -type f \
    -name 'katzbox-db-*.dump.gpg' \
    -mmin "+$RETENTION_MINUTES" -delete

find "$BACKUP_DIR" -maxdepth 1 -type f \
    -name 'katzbox-db-*.dump.gpg.sha256' \
    -mmin "+$RETENTION_MINUTES" -delete

find "$SECONDARY_POSTGRES" -maxdepth 1 -type f \
    -name 'katzbox-db-*.dump.gpg' \
    -mmin "+$RETENTION_MINUTES" -delete

find "$SECONDARY_POSTGRES" -maxdepth 1 -type f \
    -name 'katzbox-db-*.dump.gpg.sha256' \
    -mmin "+$RETENTION_MINUTES" -delete

echo "Backup completed successfully."
