# Katz-box

A local-first, modular social platform starter. The web client is an interactive mock-data prototype; the Rust API is a runnable foundation, not a production federation/RTC service.

## Quick start (Ubuntu 24.04)

```bash
sudo apt update && sudo apt install -y build-essential pkg-config libssl-dev
# Install Rust using https://rustup.rs if needed
cd apps/api
cargo run
```

Open `http://127.0.0.1:3000`. For the complete interactive UI, open `apps/web/index.html` directly or serve the folder:

```bash
cd apps/web
python3 -m http.server 5173
```

## Workspace

- `apps/api`: Axum/Tokio API, health endpoint, WebSocket presence room, payment URI validation stub.
- `apps/web`: dependency-free responsive prototype with localStorage-backed interactions.
- `crates/core`: shared Rust domain types and payment URI validation.
- `infra/postgres/schema.sql`: PostgreSQL schema.
- `docs/API.md`: REST/WebSocket contract.
- `docs/THREAT_MODEL.md`: privacy boundaries and production requirements.
- `infra/livekit/livekit.yaml.example`: SFU deployment example.

## Product principles

Chronological by default. No engagement-ranked feed, paid reach, political trend injection, or opaque boosts. Discovery is opt-in and labeled. Moderation and community context should be transparent, appealable, and documented. Users can disable modules.

## Important implementation boundary

The prototype's data and interactions are local demo state. DID authentication is a stub, presence is in-memory per process, payment URI validation is syntactic, and no real messages, payments, federation, E2EE, media uploads, or WebRTC calls are performed. Never describe these stubs as secure production features.

For production, add migrations, authorization, rate limits, audit trails, abuse reporting, key management, federation conformance tests, encrypted media/message storage, backups, observability, and independent security review. Enforce WebRTC relay-only at both client and SFU/network layers; a UI toggle alone is not enforcement.
Open source platform
