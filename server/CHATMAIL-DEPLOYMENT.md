# Chatmail deployment plan for Movo

## Current state

- The Movo API image includes the official Chatmail Core RPC executable, pinned to release v2.68.0 and verified against the published SHA-256 checksums.
- `GET /chatmail/healthz` checks that the executable runs and that `DC_ACCOUNTS_PATH` can be created.
- This endpoint is only an installation check. The API does not yet create or configure user accounts, process RPC requests, or deliver messages through a relay.
- The current Render API service is on the Free plan. Its filesystem is ephemeral, so it must not store Chatmail account databases, blobs, or private account state.

## Required infrastructure

Chatmail Core and a Chatmail relay are separate components.

1. **Movo API + Chatmail Core:** run on a host with a persistent local filesystem volume mounted at `/var/lib/movo/chatmail`. Keep `DC_ACCOUNTS_PATH` pointed at that directory. Back it up securely and restrict access to the service account.
2. **Chatmail relay:** deploy the official `chatmail/relay` project on a separate Debian 12 server with at least 1 GB RAM, one CPU, and storage. The relay needs reachable SMTP, submission, IMAPS, and HTTPS ports.
3. **Domain and DNS:** control a fully qualified domain for the relay and configure the DNS records required by the relay deployment tool. The relay's setup script validates DNS and provisions TLS.
4. **Account onboarding:** implement the Movo-to-Core JSON-RPC flow only after the relay is reachable and persistent Core storage is available. Keep relay credentials and account setup secrets server-side.

## Why Render Free is not enough

The current Movo API service is on Render Free. That is suitable for the present stateless API smoke test, but not for storing SQLite account databases and encryption state. Do not enable account creation until the service has a persistent volume or is moved to a host with durable storage.

The relay itself also needs system-level mail services and inbound mail ports; it should not be deployed as a normal Render web service.

## Next implementation steps

1. Provision persistent storage for the Movo API/Core process.
2. Provision the Chatmail relay server and domain, then run its DNS and service checks.
3. Add a supervised JSON-RPC process with request IDs, response routing, event forwarding, and graceful restart.
4. Add a PostgreSQL mapping from each Movo user to their Chatmail Core account ID.
5. Implement account setup, contacts, chat list, message send/read, and attachment routes through Core.
6. Add integration tests against a disposable relay account before enabling real users.

## Official references

- [Chatmail relay setup guide](https://github.com/chatmail/relay/blob/main/doc/source/getting_started.rst)
- [Chatmail relay repository](https://github.com/chatmail/relay)
- [Chatmail Core RPC server](https://github.com/chatmail/core/tree/main/deltachat-rpc-server)
- [Chatmail Core releases](https://github.com/chatmail/core/releases)
