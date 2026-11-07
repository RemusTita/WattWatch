// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Pings /health (and /auth/status) for the connection line on the sign-in and
// register screens, debounced while the server address is typed.
import { useEffect, useState } from 'react';

import { ApiClient } from './api';
import { authStatusSchema, healthSchema } from './schemas';

export type ServerCheck =
  | { state: 'checking' }
  | { state: 'ok'; latencyMs: number; version: string; setupRequired: boolean }
  | { state: 'error'; message: string };

export function useServerCheck(baseUrl: string, delayMs = 400): ServerCheck {
  // The result remembers which address it belongs to; a new address reads as
  // "checking" until its own result arrives.
  const [result, setResult] = useState<{ url: string; check: ServerCheck } | null>(null);
  useEffect(() => {
    let cancelled = false;
    const setCheck = (check: ServerCheck) => setResult({ url: baseUrl, check });
    const timer = setTimeout(async () => {
      const api = new ApiClient({ baseUrl: () => baseUrl, token: () => null, timeoutMs: 4000 });
      const started = Date.now();
      try {
        const health = await api.get('/health', healthSchema);
        const latencyMs = Date.now() - started;
        const status = await api.get('/auth/status', authStatusSchema);
        if (!cancelled) {
          setCheck({ state: 'ok', latencyMs, version: health.version, setupRequired: status.setup_required });
        }
      } catch (e) {
        if (!cancelled) setCheck({ state: 'error', message: (e as Error).message });
      }
    }, delayMs);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [baseUrl, delayMs]);
  return result?.url === baseUrl ? result.check : { state: 'checking' };
}
