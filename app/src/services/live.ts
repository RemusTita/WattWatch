// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// WebSocket client for the live stream (/api/v1/ws). Sends the
// token as the first message, validates every message with zod, keeps the
// connection alive with JSON pings and reconnects with exponential backoff.
import { z } from 'zod';

import { snapshotSchema, type Snapshot } from './schemas';

const CLOSE_UNAUTHORIZED = 4401;
const PING_EVERY_MS = 20_000;

export type ConnectionState = 'connecting' | 'open' | 'reconnecting';

export const alertEventSchema = z.object({
  type: z.literal('alert'),
  event: z.enum(['raised', 'cleared', 'acknowledged']),
  id: z.number(),
  rule: z.string(),
  value: z.number(),
  threshold: z.number(),
  ts: z.string(),
});
export type AlertEvent = z.infer<typeof alertEventSchema>;

const serverMessage = z.discriminatedUnion('type', [
  snapshotSchema,
  alertEventSchema,
  z.object({ type: z.literal('auth_ok'), username: z.string(), role: z.string() }),
  z.object({ type: z.literal('pong') }),
]);

/** 1 s, 2 s, 4 s ... capped at 30 s, plus up to 20 % jitter. */
function backoffDelay(attempt: number, random = Math.random): number {
  const base = Math.min(30_000, 1000 * 2 ** attempt);
  return Math.round(base * (1 + 0.2 * random()));
}

type SocketLike = {
  send(data: string): void;
  close(code?: number): void;
  onopen: (() => void) | null;
  onmessage: ((e: { data: unknown }) => void) | null;
  onclose: ((e: { code: number }) => void) | null;
  onerror: (() => void) | null;
};

export type LiveClientOptions = {
  url: () => string;
  token: () => string | null;
  onSnapshot: (s: Snapshot) => void;
  onAlert?: (e: AlertEvent) => void;
  onState: (s: ConnectionState) => void;
  onUnauthorized: () => void;
  createSocket?: (url: string) => SocketLike;
};

export class LiveClient {
  private socket: SocketLike | null = null;
  private attempt = 0;
  private stopped = true;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private pingTimer: ReturnType<typeof setInterval> | null = null;

  constructor(private readonly opts: LiveClientOptions) {}

  start() {
    if (!this.stopped) return;
    this.stopped = false;
    this.connect();
  }

  stop() {
    this.stopped = true;
    this.clearTimers();
    const s = this.socket;
    this.socket = null;
    if (s) {
      s.onclose = null;
      s.close(1000);
    }
  }

  private clearTimers() {
    if (this.reconnectTimer) clearTimeout(this.reconnectTimer);
    if (this.pingTimer) clearInterval(this.pingTimer);
    this.reconnectTimer = null;
    this.pingTimer = null;
  }

  private connect() {
    this.opts.onState(this.attempt === 0 ? 'connecting' : 'reconnecting');
    const create = this.opts.createSocket ?? ((url: string) => new WebSocket(url) as unknown as SocketLike);
    let socket: SocketLike;
    try {
      socket = create(this.opts.url());
    } catch {
      this.scheduleReconnect();
      return;
    }
    this.socket = socket;

    socket.onopen = () => {
      socket.send(JSON.stringify({ type: 'auth', token: this.opts.token() ?? '' }));
    };
    socket.onmessage = (e) => {
      let parsed: z.infer<typeof serverMessage>;
      try {
        const result = serverMessage.safeParse(JSON.parse(String(e.data)));
        if (!result.success) return;
        parsed = result.data;
      } catch {
        return;
      }
      switch (parsed.type) {
        case 'auth_ok':
          this.attempt = 0;
          this.opts.onState('open');
          this.pingTimer = setInterval(() => socket.send(JSON.stringify({ type: 'ping' })), PING_EVERY_MS);
          break;
        case 'snapshot':
          this.opts.onSnapshot(parsed);
          break;
        case 'alert':
          this.opts.onAlert?.(parsed);
          break;
        case 'pong':
          break;
      }
    };
    socket.onerror = () => {
      // onclose follows and handles the reconnect.
    };
    socket.onclose = (e) => {
      this.socket = null;
      this.clearTimers();
      if (this.stopped) return;
      if (e.code === CLOSE_UNAUTHORIZED) {
        this.stopped = true;
        this.opts.onUnauthorized();
        return;
      }
      this.scheduleReconnect();
    };
  }

  private scheduleReconnect() {
    if (this.stopped) return;
    this.opts.onState('reconnecting');
    const delay = backoffDelay(this.attempt);
    this.attempt += 1;
    this.reconnectTimer = setTimeout(() => this.connect(), delay);
  }
}
