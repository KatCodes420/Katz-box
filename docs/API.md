# API and realtime contract (v1 draft)

All writes require authenticated actor context, authorization checks, CSRF/origin protection where applicable, rate limits, idempotency keys, and schema validation. JSON examples are illustrative.

## REST
- `GET /health` — liveness and process metrics (no secrets).
- `POST /v1/auth/did/challenge` — issue short-lived nonce bound to DID, origin, and audience.
- `POST /v1/auth/did/verify` — verify signature and consume nonce; return short-lived session.
- `GET /v1/feed?cursor=...&mode=following|pulse|custom&feed_id=...` — cursor pagination. Following is chronological; Pulse is explicitly opt-in and source-labeled.
- `POST /v1/posts` / `PATCH /v1/posts/{id}` / `DELETE /v1/posts/{id}` — optimistic client mutation with `Idempotency-Key`.
- `GET|POST /v1/posts/{id}/comments`; `POST /v1/comments/{id}/vote` — one vote per actor, server-calculated score.
- `POST /v1/notes/{id}/vote` — helpfulness vote with anti-brigading controls.
- `GET /v1/videos`; `GET /v1/videos/{id}` — metadata and signed CDN manifest URL.
- `POST /v1/servers/{id}/channels/{id}/join` — membership-gated channel join.
- `POST /v1/rtc/token` — room-scoped, short-lived SFU token. Server validates membership and issues grants with publish/subscribe permissions.
- `GET|POST /v1/boards`; `PUT /v1/boards/{id}/items/{post_id}`.
- `GET|POST /v1/conversations/{id}/messages` — ciphertext-only payloads; client-side E2EE envelope.

## WebSocket
`GET /v1/presence/ws?ticket=<single-use-ticket>` upgrades to WebSocket. Obtain ticket over authenticated HTTPS; never put bearer tokens in query strings.

Client events:
```json
{"type":"presence.join","room_id":"..."}
{"type":"presence.leave","room_id":"..."}
{"type":"presence.typing","conversation_id":"...","active":true}
{"type":"feed.subscribe","feed_id":"following","cursor":"..."}
```
Server events:
```json
{"type":"presence.snapshot","room_id":"...","members":[]}
{"type":"presence.delta","room_id":"...","joined":[],"left":[]}
{"type":"feed.insert","post":{},"cursor":"..."}
{"type":"feed.invalidate","reason":"moderation"}
```

## Optimistic writes
Generate a client UUID and apply local state immediately. Send the UUID as idempotency key. Server responds with canonical entity/version; reconcile on success. On failure, roll back and show a retryable explanation. Never silently discard edits or votes.

## SFU token issuance
Tokens are short-lived, room-scoped, actor-bound, and least-privilege. The media deployment must enforce relay-only ICE (`iceTransportPolicy: "relay"`), TURN credentials, and network policy that prevents direct peer paths. Token issuance alone cannot guarantee IP privacy.
