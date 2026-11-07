// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
import { useApi, useAuthedQuery } from './auth';
import { energySummarySchema, type SummaryRange, tariffSchema } from './schemas';

export function useEnergySummary(range: SummaryRange) {
  const api = useApi();
  return useAuthedQuery({
    queryKey: ['energy-summary', range],
    queryFn: () => api.get(`/energy/summary?range=${range}`, energySummarySchema),
    refetchInterval: 60_000,
  });
}

export function useTariff() {
  const api = useApi();
  return useAuthedQuery({
    queryKey: ['tariff'],
    queryFn: () => api.get('/tariff', tariffSchema),
    refetchInterval: 10 * 60_000,
  });
}

/** "24.5p" from pence (one decimal, trailing .0 kept like the design). */
export function pence(p: number): string {
  return `${p.toFixed(1)}p`;
}

/** "6% less than the week before" and whether it is good news. */
export function changeText(pct: number | null, range: SummaryRange): { text: string; good: boolean } | null {
  if (pct === null) return null;
  const than = {
    today: 'yesterday by this time',
    week: 'the week before',
    month: 'last month',
    year: 'last year',
  }[range];
  const rounded = Math.round(Math.abs(pct));
  if (rounded === 0) return { text: `About the same as ${than}`, good: true };
  return pct < 0
    ? { text: `${rounded}% less than ${than}`, good: true }
    : { text: `${rounded}% more than ${than}`, good: false };
}
