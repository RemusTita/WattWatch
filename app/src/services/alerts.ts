// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Alert helpers: names, colours, value formatting and the active-alert list
// kept up to date from WebSocket events.
import { useQueryClient } from '@tanstack/react-query';

import { thousands } from './format';
import type { AlertEvent } from './live';
import type { Alert, RuleKind } from './schemas';
import { colors } from '@/theme';

export const RULES: Record<RuleKind, { name: string; color: string; unit: string; see: { label: string; href: '/power' | '/climate' } }> = {
  high_power: { name: 'High power', color: colors.accent, unit: 'W', see: { label: 'See power', href: '/power' } },
  high_temperature: { name: 'High temperature', color: colors.temperature, unit: '°C', see: { label: 'See climate', href: '/climate' } },
  high_humidity: { name: 'High humidity', color: colors.humidity, unit: '%RH', see: { label: 'See climate', href: '/climate' } },
};

/** "3,120 W", "26.4 °C", "71 %RH" */
export function formatRuleValue(rule: RuleKind, v: number): string {
  if (rule === 'high_power') return `${thousands(Math.round(v))} W`;
  if (rule === 'high_temperature') return `${v.toFixed(1)} °C`;
  return `${Math.round(v)} %RH`;
}

/** The threshold without decimals where the design has none: "3,000 W", "26 °C", "70 %RH". */
export function formatLimit(rule: RuleKind, v: number): string {
  if (rule === 'high_temperature') return `${Number.isInteger(v) ? v : v.toFixed(1)} °C`;
  return formatRuleValue(rule, v);
}

/** An active alert as the app tracks it. */
export type ActiveAlert = Pick<Alert, 'id' | 'rule' | 'value' | 'threshold' | 'raised_at'> & {
  acknowledged_at?: string | null;
};

/** Alerts nobody has acknowledged yet: these drive the bell badge and the banner. */
export function unacknowledged(list: ActiveAlert[]): ActiveAlert[] {
  return list.filter((a) => !a.acknowledged_at);
}

/** Applies a pushed event to the list of active alerts. */
export function applyAlertEvent(list: ActiveAlert[], e: AlertEvent): ActiveAlert[] {
  if (e.event === 'cleared') return list.filter((a) => a.id !== e.id);
  if (e.event === 'acknowledged') return list.map((a) => (a.id === e.id ? { ...a, acknowledged_at: e.ts } : a));
  if (list.some((a) => a.id === e.id) || !(e.rule in RULES)) return list;
  return [{ id: e.id, rule: e.rule as RuleKind, value: e.value, threshold: e.threshold, raised_at: e.ts }, ...list];
}

/** Refetches alert lists after a push, so open screens update too. */
export function useInvalidateAlerts() {
  const qc = useQueryClient();
  return () => qc.invalidateQueries({ queryKey: ['alerts'] });
}
