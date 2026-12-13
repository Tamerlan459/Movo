# Movo P2P signaling relay

This Cloudflare Worker is only a WebRTC signaling relay. It forwards offer,
answer, and ICE negotiation messages between at most two peers in a room.

**It does not relay chat messages, files, audio, or video.** Those are intended
to travel directly between browsers through WebRTC DataChannels / media tracks.

## Free deployment

1. Create a Cloudflare account and install Node.js + Wrangler on a development
   machine, or use Cloudflare's browser-based editor.
2. From this directory run:
   ```sh
   npx wrangler login
   npx wrangler deploy
   ```
3. Copy the deployed Worker URL into the Movo client configuration.

The Worker uses a SQLite-backed Durable Object for ephemeral room signaling.
The room identifier must be generated client-side using at least 192 bits of
cryptographically secure randomness and encoded as base64url.

## Protocol

Connect to `wss://<worker-host>/signal/<room-id>`.

Server events:
- `waiting-for-peer`
- `peer-present`
- `peer-joined`
- `peer-left`
- `signal` with a nested `payload`

Client messages:
- `{"type":"offer","payload":{...}}`
- `{"type":"answer","payload":{...}}`
- `{"type":"ice","payload":{...}}`

The relay accepts at most two WebSocket peers per room and rejects signaling
messages larger than 64 KiB. Room IDs act as bearer secrets in this first
prototype. They are not a replacement for account authentication or a
cryptographic peer-identity check.

## Current limitations

- No offline delivery or message history.
- No TURN relay: direct WebRTC connectivity can fail on restrictive NATs.
- No user authentication, room expiry policy, or abuse throttling yet.
- This is a signaling prototype, not a complete chat backend.

Before production, add authenticated room membership, short room lifetimes,
strict SDP/ICE schema validation, rate limits, and a reviewed peer-key
verification flow.
