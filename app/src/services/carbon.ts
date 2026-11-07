// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
import { useApi, useAuthedQuery } from './auth';
import { carbonCurrentSchema, carbonTodaySchema } from './schemas';
import type { PillTone } from '@/components/ui';
import { colors } from '@/theme';

export function useCarbonCurrent() {
  const api = useApi();
  return useAuthedQuery({
    queryKey: ['carbon-current'],
    queryFn: () => api.get('/carbon/current', carbonCurrentSchema),
    refetchInterval: 5 * 60_000,
  });
}

export function useCarbonToday() {
  const api = useApi();
  return useAuthedQuery({
    queryKey: ['carbon-today'],
    queryFn: () => api.get('/carbon/today', carbonTodaySchema),
    refetchInterval: 5 * 60_000,
  });
}

/** Colour for the API's intensity bands (very low, low, moderate, high, very high). */
export function indexTone(index: string): PillTone {
  if (index === 'very low' || index === 'low') return 'good';
  if (index === 'moderate') return 'warn';
  return 'danger';
}

export function indexColor(index: string): string {
  const tone = indexTone(index);
  return tone === 'good' ? colors.good : tone === 'warn' ? colors.accent : colors.danger;
}

/** "very high" -> "Very high" */
export function indexLabel(index: string): string {
  return index.charAt(0).toUpperCase() + index.slice(1);
}
