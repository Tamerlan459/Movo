# Movo

Movo is being rebuilt as a Rust-based messenger. The migration is developed on the `rust-rebuild` branch; the existing `main` branch remains the legacy Firebase application until feature parity and data migration are verified.

## New architecture

- **Web:** Leptos + WebAssembly, built with Trunk.
- **API:** Axum on Tokio.
- **Database:** PostgreSQL with SQLx migrations.
- **Realtime:** WebSocket (implementation phase).
- **Authentication:** Google OAuth / OpenID Connect only. No Firebase Authentication.
- **Files:** planned S3-compatible object storage, with P2P transfer retained where appropriate.
- **Privacy:** end-to-end encrypted message payloads; the server stores ciphertext and wrapped content keys.

Google is used only as the identity provider. User profiles, sessions, chats, messages, presence, official news, rate limits, and transfer signaling belong to Movo's own backend.

## Repository layout

- `server/` - Axum API and PostgreSQL migrations.
- `web/` - Leptos browser client.
- `src/` - legacy client retained during migration for reference and data/feature parity checks.

## Local development

Requirements: stable Rust, PostgreSQL, and Trunk.

```bash
cp .env.example .env
# Create a PostgreSQL database and set DATABASE_URL in .env
cargo run -p movo-server
```

In another terminal:

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk
trunk serve
```

The API health endpoint is `GET /health`. The browser client is an initial scaffold; Google OAuth, session handling, chat APIs, WebSocket messaging, P2P signaling, and S3 integration are not yet implemented.

## Migration safety

Do not delete or disable the Firebase project while migration is in progress. Existing Firebase users and records must be exported, mapped to stable Movo UUIDs, and imported. Existing E2EE private keys are device-held and must not be replaced or uploaded to the server. The legacy app stays available until the new app has passed integration tests.
