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
- Password-reset request and confirmation endpoints with one-time random tokens; only SHA-256 token hashes are stored.
- Reset tokens expire after 30 minutes, are single-use, and password changes revoke every active session.
- SMTP delivery uses STARTTLS; reset requests return a generic response to avoid account enumeration.
- Initial schema for users, identities, sessions, devices, conversations,
  ciphertext-only messages, and delivery/read receipts.

## Conversation and encrypted-message routes

- `POST /v1/conversations` creates a direct, group, or channel conversation. JSON: `kind`, optional `title`, and `member_ids` (UUID array).
- `GET /v1/conversations` lists the authenticated user's active conversations.
- `POST /v1/conversations/{conversation_id}/messages` stores a ciphertext-only message. JSON: `client_message_id`, base64url `ciphertext`, base64url `nonce`, and `protocol_version`.
- `GET /v1/conversations/{conversation_id}/messages` returns the latest 100 messages, newest first.

Every conversation/message request requires a valid session. Message reads and writes verify active membership. Writes require the configured Origin. The API treats message bodies as opaque bytes and never decrypts them; a client-side encryption protocol and key management are still required before these endpoints provide E2EE.

## Authentication routes

- `POST /v1/auth/register` JSON: `email`, `display_name`, `password`.
- `POST /v1/auth/login` JSON: `email`, `password`.
- `POST /v1/auth/logout` revokes the current session.
- `POST /v1/auth/password/forgot` JSON: `email`; sends a reset link when a password account exists.
- `POST /v1/auth/password/reset` JSON: `token`, `new_password`; consumes the one-time link and revokes active sessions.
- `GET /v1/auth/me` returns the current account.

Passwords must be 12-128 characters. Login failures use a generic response.
Login attempts are throttled per normalized email over a 15-minute window.

## Container deployment

A production Dockerfile is provided at `server/Dockerfile`. Build with
`server` as the Docker build context:

```sh
docker build -t movo-api ./server
docker run --rm -p 8080:8080 \
  -e DATABASE_URL="$DATABASE_URL" \
  -e WEB_ORIGIN="https://tamerlan459.github.io" \
  -e FRONTEND_URL="https://tamerlan459.github.io/Movo/" \
  -e COOKIE_SECURE=true \
  movo-api
```

Set production secrets in the hosting provider's secret manager, not in the
command line or repository. Configure a managed PostgreSQL database and pass its
connection URL as `DATABASE_URL`. The container listens on `0.0.0.0:8080`;
the platform must route its public HTTPS endpoint to container port 8080.
The API applies database migrations at startup. Configure the platform's
health check to use `/healthz` (liveness) and `/readyz` (database readiness).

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

Email verification, Google ID-token validation hardening,
CSRF token strategy for cross-site deployments, distributed IP/device rate
limits, session rotation policy, audit logging, and independent security review
must be completed before public launch. Configure `COOKIE_SECURE=true` and
serve the API only over HTTPS in production.

Never commit `.env`, database passwords, OAuth client secrets, session tokens,
or private encryption keys. Production secrets belong in the hosting provider's
secret manager.

## Google OAuth

Google sign-in endpoints:

- `GET /v1/auth/google` starts the authorization-code flow.
- `GET /v1/auth/google/callback` validates the one-time state cookie, PKCE verifier,
  exchanges the code server-side, and reads the verified Google profile.
- A verified Google identity creates an account and server session. Existing email
  accounts are not silently linked; the user must use the existing sign-in method.

Set `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_REDIRECT_URI`, and
`FRONTEND_URL` in the API host's secret/configuration settings. Register the exact
callback URL in Google Cloud Console. Keep the client secret only on the API server.

Google OAuth remains unavailable until those provider credentials and a deployed API
callback URL are configured. This repository does not contain credentials.

## Password reset email

Configure all five SMTP variables on the API host: `SMTP_HOST`, `SMTP_PORT`,
`SMTP_USERNAME`, `SMTP_PASSWORD`, and `SMTP_FROM`. The server uses SMTP STARTTLS
(usually port 587). Keep the SMTP password in the host's secret manager, never in Git.
The reset URL is built from `FRONTEND_URL` with a `reset_token` query parameter.
The frontend must provide a reset-password screen that submits this token to
`POST /v1/auth/password/reset`. Until SMTP is configured, requests intentionally
return the same generic response but no email can be delivered.


## Chatmail Core integration

The container now includes the official, checksum-verified `deltachat-rpc-server` release from `chatmail/core`. The API exposes `GET /chatmail/healthz` to verify the binary and account-directory availability. The RPC server uses JSON Lines over standard input/output; it is not exposed directly to browsers. The image sets `DC_ACCOUNTS_PATH=/var/lib/movo/chatmail`.

This is the engine-installation stage, not yet a complete messaging migration. Before enabling user accounts, configure a Chatmail relay/domain and attach durable storage for `DC_ACCOUNTS_PATH`. The current Render service is on the Free plan, which has no persistent disk; its account directory is ephemeral and must be treated as a development-only check. Do not create real user accounts or store encryption state there. Move the API to a host with a persistent volume before activating Chatmail accounts. The existing PostgreSQL data and message routes remain untouched until the Chatmail account lifecycle, identity mapping, and message/event bridge are implemented and tested.


## Chatmail deployment

See [CHATMAIL-DEPLOYMENT.md](CHATMAIL-DEPLOYMENT.md) for the required relay, domain, and persistent-storage setup before enabling accounts.
