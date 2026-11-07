// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// History queries and small helpers for charts.
import { useApi, useAuthedQuery } from './auth';
import { type HistoryPoint, historySchema } from './schemas';

export type Series = { t: number; v: number }[];

export const RANGES = {
  '5m': { label: '5 min', ms: 5 * 60_000, resolution: '10s', refetchMs: 10_000 },
  '1h': { label: '1 hour', ms: 3_600_000, resolution: '1m', refetchMs: 30_000 },
  '24h': { label: '24 hours', ms: 86_400_000, resolution: '15m', refetchMs: 300_000 },
  '7d': { label: '7 days', ms: 7 * 86_400_000, resolution: '1h', refetchMs: 600_000 },
} as const;
export type RangeKey = keyof typeof RANGES;

export function useHistory(range: RangeKey, metrics: string[]) {
  const api = useApi();
  const r = RANGES[range];
  return useAuthedQuery({
    queryKey: ['history', range, metrics.join(',')],
    queryFn: () => {
      const to = new Date();
      const from = new Date(to.getTime() - r.ms);
      const q = new URLSearchParams({
        from: from.toISOString(),
        to: to.toISOString(),
        resolution: r.resolution,
        metrics: metrics.join(','),
      });
      return api.get(`/history?${q.toString()}`, historySchema);
    },
    refetchInterval: r.refetchMs,
  });
}

/** One metric as a time series, skipping missing values. */
export function series(points: HistoryPoint[] | undefined, metric: string): Series {
  return (points ?? [])
    .map((p) => ({ t: Date.parse(p.ts), v: p[metric] }))
    .filter((p): p is { t: number; v: number } => typeof p.v === 'number');
}

export function stats(s: Series): { min: number; max: number; avg: number; maxAt: number } | null {
  if (s.length === 0) return null;
  let min = Infinity;
  let max = -Infinity;
  let maxAt = s[0].t;
  let sum = 0;
  for (const p of s) {
    min = Math.min(min, p.v);
    if (p.v > max) {
      max = p.v;
      maxAt = p.t;
    }
    sum += p.v;
  }
  return { min, max, avg: sum / s.length, maxAt };
}

/**
 * Round axis ticks from zero: about three steps of 1, 2, 2.5 or 5 times a
 * power of ten. 2261 -> 0, 1k, 2k, 3k; 600 -> 0, 250, 500, 750.
 */
export function axisTicks(max: number): number[] {
  const target = Math.max(max, 1) / 2.5;
  const mag = 10 ** Math.floor(Math.log10(target));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= target) ?? 10 * mag;
  const top = Math.max(step, Math.ceil(max / step) * step);
  const ticks: number[] = [];
  for (let v = 0; v <= top + step / 1000; v += step) ticks.push(Number(v.toPrecision(6)));
  return ticks;
}

/** "1k", "2.5k", "500" */
export function shortNumber(v: number): string {
  if (v >= 1000) return `${Number((v / 1000).toFixed(1))}k`;
  return String(Math.round(v));
}
