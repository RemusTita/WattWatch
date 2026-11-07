// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Keeps one WebSocket open while signed in and shares the latest snapshot,
// the connection state and a 5-minute power buffer (for the sparkline).
import { createContext, type ReactNode, useContext, useEffect, useState } from 'react';

import { type ActiveAlert, applyAlertEvent } from './alerts';
import { useAuth } from './auth';
import { websocketUrl } from './config';
import { type AlertEvent, type ConnectionState, LiveClient } from './live';
import { alertListSchema, historySchema, type LiveStatus, type Snapshot } from './schemas';
import { api, session } from './session';

const WINDOW_MS = 5 * 60_000;

export type PowerPoint = { t: number; w: number };

/** What the user sees: data is live, stale (no fresh reading) or offline (no connection). */
export type DisplayState = 'live' | 'stale' | 'offline' | 'connecting';

type LiveContextValue = {
  snapshot: Snapshot | null;
  connection: ConnectionState;
  receivedAt: number | null;
  power: PowerPoint[];
  lastAlert: AlertEvent | null;
  /** Alerts raised and not cleared, newest first; updated the moment a push arrives. */
  activeAlerts: ActiveAlert[];
};

const LiveContext = createContext<LiveContextValue | null>(null);

export function displayState(
  connection: ConnectionState,
  status: LiveStatus | undefined,
  receivedAt: number | null,
  now: number,
): DisplayState {
  if (connection !== 'open') return receivedAt === null && connection === 'connecting' ? 'connecting' : 'offline';
  if (!status || status === 'unavailable') return 'stale';
  if (status === 'stale' || receivedAt === null || now - receivedAt > 5000) return 'stale';
  return 'live';
}

/** Merges stored history under the live points (live wins where they overlap). */
function mergeHistory(live: PowerPoint[], stored: PowerPoint[]): PowerPoint[] {
  const firstLive = live[0]?.t ?? Infinity;
  return [...stored.filter((p) => p.t < firstLive), ...live];
}

/** Appends a point and drops everything older than the window. */
function appendPoint(points: PowerPoint[], p: PowerPoint, windowMs = WINDOW_MS): PowerPoint[] {
  const cutoff = p.t - windowMs;
  const kept = points.filter((x) => x.t >= cutoff && x.t < p.t);
  kept.push(p);
  return kept;
}

export function LiveProvider({ children }: { children: ReactNode }) {
  const { serverUrl, status } = useAuth();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [connection, setConnection] = useState<ConnectionState>('connecting');
  const [receivedAt, setReceivedAt] = useState<number | null>(null);
  const [power, setPower] = useState<PowerPoint[]>([]);
  const [lastAlert, setLastAlert] = useState<AlertEvent | null>(null);
  const [activeAlerts, setActiveAlerts] = useState<ActiveAlert[]>([]);

  useEffect(() => {
    if (status !== 'signedIn') return;
    const client = new LiveClient({
      url: () => websocketUrl(serverUrl),
      token: () => session.token,
      onState: (s) => {
        setConnection(s);
        if (s === 'open') {
          // Catch up on alerts raised while we were not connected.
          api
            .get('/alerts?state=active', alertListSchema)
            .then((list) => setActiveAlerts(list))
            .catch(() => {});
          // Fill the sparkline with the last five minutes from the server.
          const to = new Date();
          const q = new URLSearchParams({
            from: new Date(to.getTime() - WINDOW_MS).toISOString(),
            to: to.toISOString(),
            resolution: '10s',
            metrics: 'active_w',
          });
          api
            .get(`/history?${q.toString()}`, historySchema)
            .then((h) => {
              const stored = h.points
                .filter((p) => typeof p.active_w === 'number')
                .map((p) => ({ t: Date.parse(p.ts), w: p.active_w as number }));
              setPower((live) => mergeHistory(live, stored));
            })
            .catch(() => {});
        }
      },
      onSnapshot: (s) => {
        setSnapshot(s);
        setReceivedAt(Date.now());
        if (s.status === 'live' && s.power) {
          const point = { t: Date.parse(s.ts), w: s.power.active_w };
          setPower((pts) => appendPoint(pts, point));
        }
      },
      onAlert: (e) => {
        setLastAlert(e);
        setActiveAlerts((list) => applyAlertEvent(list, e));
      },
      onUnauthorized: () => session.onUnauthorized(),
    });
    client.start();
    return () => client.stop();
  }, [serverUrl, status]);

  const value: LiveContextValue = {
    snapshot,
    connection,
    receivedAt,
    power,
    lastAlert,
    activeAlerts,
  };
  return <LiveContext.Provider value={value}>{children}</LiveContext.Provider>;
}

export function useLive(): LiveContextValue {
  const ctx = useContext(LiveContext);
  if (!ctx) throw new Error('useLive must be used inside LiveProvider');
  return ctx;
}

/** Like `useLive`, but `null` outside the signed-in area. */
export function useOptionalLive(): LiveContextValue | null {
  return useContext(LiveContext);
}
