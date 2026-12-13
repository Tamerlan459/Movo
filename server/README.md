# Movo API

Rust API foundation using Axum and PostgreSQL.

## Current scope

- PostgreSQL connection pool.
- Versioned SQL migrations.
- `GET /healthz` process health endpoint.
- `GET /readyz` database readiness endpoint.
- Explicit single-origin CORS configuration.
- Initial schema for accounts, password credentials, sessions, devices,
  conversations, ciphertext-only messages, and delivery/read receipts.

Authentication, Google OAuth callbacks, WebSocket messaging, MLS key management,
file uploads, and calls are **not implemented yet**. The schema is a starting
point, not a claim that end-to-end encryption is already active.

## Local development

1. Install Rust and PostgreSQL.
2. Create a database named `movo` and a local database role.
3. Copy `.env.example` to `.env` and set `DATABASE_URL`.
4. Run:

```sh
cargo run --manifest-path server/Cargo.toml
```

The API listens on `127.0.0.1:8080` by default. It applies pending migrations
at startup. Check `/healthz` and `/readyz`.

Never commit `.env`, database passwords, OAuth client secrets, session tokens,
or private encryption keys. Production secrets belong in the hosting provider's
secret manager.
