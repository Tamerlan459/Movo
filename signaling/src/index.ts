export interface Env {
  ROOMS: DurableObjectNamespace<Room>;
}

type SignalMessage = {
  type: "offer" | "answer" | "ice";
  payload: Record<string, unknown>;
};

const ROOM_ID_PATTERN = /^[A-Za-z0-9_-]{32,64}$/;
const MAX_SIGNAL_BYTES = 64 * 1024;

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const match = url.pathname.match(/^\/signal\/([A-Za-z0-9_-]+)$/);

    if (!match || !ROOM_ID_PATTERN.test(match[1])) {
      return new Response("Not found", { status: 404 });
    }

    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("WebSocket upgrade required", { status: 426 });
    }

    const room = env.ROOMS.get(env.ROOMS.idFromName(match[1]));
    return room.fetch(request);
  },
};

export class Room {
  constructor(private readonly ctx: DurableObjectState) {}

  async fetch(request: Request): Promise<Response> {
    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("WebSocket upgrade required", { status: 426 });
    }

    const existing = this.ctx.getWebSockets();
    if (existing.length >= 2) {
      return new Response("Room is full", { status: 409 });
    }

    const pair = new WebSocketPair();
    const client = pair[0];
    const server = pair[1];

    this.ctx.acceptWebSocket(server);

    if (existing.length === 1) {
      this.send(existing[0], { type: "peer-joined" });
      this.send(server, { type: "peer-present" });
    } else {
      this.send(server, { type: "waiting-for-peer" });
    }

    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(sender: WebSocket, raw: string | ArrayBuffer): Promise<void> {
    const bytes = typeof raw === "string"
      ? new TextEncoder().encode(raw).byteLength
      : raw.byteLength;

    if (bytes > MAX_SIGNAL_BYTES) {
      sender.close(1009, "Signal message too large");
      return;
    }

    let message: SignalMessage;
    try {
      const parsed: unknown = JSON.parse(typeof raw === "string"
        ? raw
        : new TextDecoder().decode(raw));

      if (
        typeof parsed !== "object" ||
        parsed === null ||
        !("type" in parsed) ||
        !("payload" in parsed) ||
        !["offer", "answer", "ice"].includes(String(parsed.type)) ||
        typeof parsed.payload !== "object" ||
        parsed.payload === null ||
        Array.isArray(parsed.payload)
      ) {
        sender.close(1008, "Invalid signaling message");
        return;
      }

      message = parsed as SignalMessage;
    } catch {
      sender.close(1008, "Invalid JSON");
      return;
    }

    for (const peer of this.ctx.getWebSockets()) {
      if (peer !== sender) this.send(peer, { type: "signal", payload: message });
    }
  }

  async webSocketClose(
    sender: WebSocket,
    code: number,
    reason: string,
    wasClean: boolean,
  ): Promise<void> {
    this.notifyPeerLeft(sender);
  }

  async webSocketError(sender: WebSocket, error: unknown): Promise<void> {
    this.notifyPeerLeft(sender);
  }

  private notifyPeerLeft(sender: WebSocket): void {
    for (const peer of this.ctx.getWebSockets()) {
      if (peer !== sender) this.send(peer, { type: "peer-left" });
    }
  }

  private send(socket: WebSocket, value: unknown): void {
    try {
      socket.send(JSON.stringify(value));
    } catch {
      // A peer may disconnect between enumeration and send.
    }
  }
}
