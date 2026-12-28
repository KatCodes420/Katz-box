#!/usr/bin/env bash
set -Eeuo pipefail

BASE="http://127.0.0.1:3000"
TMP="$(mktemp -d)"
chmod 700 "$TMP"
trap 'rm -rf "$TMP"; unset EMAIL PASSWORD' EXIT

fail() { echo "ERROR: $*" >&2; exit 1; }

for cmd in curl python3 ffmpeg psql; do
  command -v "$cmd" >/dev/null || fail "$cmd is not installed."
done

echo "Checking API..."
curl -fsS "$BASE/health" -o "$TMP/health.json" ||
  fail "API is not running on port 3000."
cat "$TMP/health.json"
echo

echo "Loading database configuration..."
set -a
. ./.env
set +a
: "${DATABASE_URL:?DATABASE_URL is missing from .env}"

echo
echo "Sign in to your Katz-box account."
read -r -p "Email: " EMAIL </dev/tty
read -r -s -p "Password: " PASSWORD </dev/tty
echo

EMAIL="$EMAIL" PASSWORD="$PASSWORD" python3 -c \
'import json,os; print(json.dumps({"email":os.environ["EMAIL"],"password":os.environ["PASSWORD"]}))' \
  > "$TMP/login.json"
unset PASSWORD

LOGIN_CODE="$(curl -sS -o "$TMP/login.json.response" -w '%{http_code}' \
  -c "$TMP/cookies.txt" \
  -H 'Content-Type: application/json' \
  -H 'X-Katzbox-Client: web' \
  --data-binary @"$TMP/login.json" "$BASE/v1/auth/login")"
rm -f "$TMP/login.json"

[[ "$LOGIN_CODE" == "200" ]] ||
  fail "Login failed (HTTP $LOGIN_CODE). Check account verification and credentials."

echo "Login successful."

USERNAME="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d.get("user",{}).get("username",""))' "$TMP/login.json.response")"
[[ -n "$USERNAME" ]] || fail "Could not read account username from login response."

AUTH=(-b "$TMP/cookies.txt" -H 'Origin: http://127.0.0.1:5173')

echo "Checking artist profile..."
ARTIST_CODE="$(curl -sS -o "$TMP/artist.json" -w '%{http_code}' \
  "${AUTH[@]}" "$BASE/v1/music/artist/me")"

if [[ "$ARTIST_CODE" == "404" ]]; then
  echo "No artist profile found. Creating one using username: $USERNAME"
  python3 -c 'import json,sys; print(json.dumps({"artist_name":sys.argv[1],"bio":"Private audio processing test."}))' \
    "$USERNAME" > "$TMP/artist-create.json"
  CODE="$(curl -sS -o "$TMP/artist-create-response.json" -w '%{http_code}' \
    "${AUTH[@]}" -H 'Content-Type: application/json' \
    --data-binary @"$TMP/artist-create.json" "$BASE/v1/music/artist")"
  [[ "$CODE" =~ ^2 ]] || fail "Artist profile creation failed (HTTP $CODE)."
elif [[ "$ARTIST_CODE" =~ ^2 ]]; then
  echo "Existing artist profile found; leaving it unchanged."
else
  fail "Artist profile check failed (HTTP $ARTIST_CODE)."
fi

STAMP="$(date +%Y%m%d-%H%M%S)"
RELEASE_TITLE="Private Worker Test $STAMP"
TRACK_TITLE="Generated Test Tone $STAMP"

python3 -c 'import json,sys; print(json.dumps({"title":sys.argv[1],"description":"Private local audio worker test.","release_type":"single","visibility":"private"}))' \
  "$RELEASE_TITLE" > "$TMP/release.json"

echo "Creating private test release..."
CODE="$(curl -sS -o "$TMP/release-response.json" -w '%{http_code}' \
  "${AUTH[@]}" -H 'Content-Type: application/json' \
  --data-binary @"$TMP/release.json" "$BASE/v1/music/releases")"
[[ "$CODE" =~ ^2 ]] || {
  cat "$TMP/release-response.json"
  fail "Release creation failed (HTTP $CODE)."
}

RELEASE_ID="$(python3 -c '
import json,sys
d=json.load(open(sys.argv[1]))
print(d.get("id") or d.get("release",{}).get("id") or "")
' "$TMP/release-response.json")"
[[ -n "$RELEASE_ID" ]] || fail "Could not find release ID in API response."

echo "Generating 8-second FLAC test audio..."
ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i "sine=frequency=440:duration=8" \
  -c:a flac "$TMP/test-tone.flac" ||
  fail "Could not generate test audio."

echo "Uploading test track..."
python3 -c 'import json,sys; print(json.dumps({"title":sys.argv[1],"track_number":1}))' \
  "$TRACK_TITLE" > "$TMP/track-fields.json"

CODE="$(curl -sS -o "$TMP/upload-response.json" -w '%{http_code}' \
  "${AUTH[@]}" \
  -F "title=$TRACK_TITLE" \
  -F "track_number=1" \
  -F "file=@$TMP/test-tone.flac;type=audio/flac" \
  "$BASE/v1/music/releases/$RELEASE_ID/tracks")"

[[ "$CODE" =~ ^2 ]] || {
  cat "$TMP/upload-response.json"
  fail "Track upload failed (HTTP $CODE)."
}

echo "Upload accepted (HTTP $CODE)."
echo
echo "Checking worker output in the database..."

for attempt in $(seq 1 30); do
  RESULT="$(psql "$DATABASE_URL" -X -A -t -F '|' \
    -c "SELECT status,
               playback_storage_key IS NOT NULL,
               playback_opus_storage_key IS NOT NULL
        FROM music_tracks
        WHERE title = '$TRACK_TITLE'
        LIMIT 1;" 2>/dev/null || true)"

  if [[ "$RESULT" == "ready|t|t" ]]; then
    echo
    echo "SUCCESS: Track is ready. Both AAC and Opus playback files exist."
    exit 0
  fi

  if [[ "$RESULT" == "failed|"* ]]; then
    echo "Worker marked the track failed: $RESULT"
    echo "Check the worker terminal for the conversion error."
    exit 1
  fi

  echo "Waiting for worker... ($attempt/30) ${RESULT:-still processing}"
  sleep 2
done

echo "Timed out waiting for conversion."
echo "Check the worker terminal and database status."
exit 1
