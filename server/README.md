# Movo API

Rust API foundation using Axum and PostgreSQL.

## Implemented

- PostgreSQL connection pool and versioned SQL migrations.
- `GET /healthz` and `GET /readyz`.
- Password registration and login using Argon2id.
- Opaque random session tokens; only SHA-256 token hashes are stored.
- HttpOnly, SameSite=Lax session cookies; Secure is enabled in production.
- Logout revokes the server-side session.
- Exact Origin checks for browser state-changing auth requests.
- Persistent per-email login throttling.
- Initial schema for users, identities, sessions, devices, conversations,
  ciphertext-only messages, and delivery/read receipts.

## Authentication routes

- `POST /v1/auth/register` JSON: `email`, `display_name`, `password`.
- `POST /v1/auth/login` JSON: `email`, `password`.
- `POST /v1/auth/logout` revokes the current session.
- `GET /v1/auth/me` returns the current account.

Passwords must be 12-128 characters. Login failures use a generic response.
Login attempts are throttled per normalized email over a 15-minute window.

## Local development

1. Install Rust and PostgreSQL.
2. Create a database named `movo` and a local database role.
3. Copy `.env.example` to `.env` and set `DATABASE_URL`.
4. Run:

```sh
cargo run --manifest-path server/Cargo.toml
```

The API listens on `127.0.0.1:8080` by default and applies pending migrations
at startup. Check `/healthz` and `/readyz`.

## Production requirements still outstanding

Email verification and password reset delivery, Google OAuth/OIDC callback,
CSRF token strategy for cross-site deployments, distributed IP/device rate
limits, session rotation policy, audit logging, and independent security review
must be completed before public launch. Configure `COOKIE_SECURE=true` and
serve the API only over HTTPS in production.

Never commit `.env`, database passwords, OAuth client secrets, session tokens,
or private encryption keys. Production secrets belong in the hosting provider's
secret manager.
