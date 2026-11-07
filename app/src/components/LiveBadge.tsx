// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
import { Pill } from './ui';
import type { DisplayState } from '@/services/LiveProvider';

const LABELS: Record<DisplayState, { tone: 'good' | 'warn' | 'danger' | 'muted'; text: string }> = {
  live: { tone: 'good', text: 'Live' },
  stale: { tone: 'warn', text: 'Stale' },
  offline: { tone: 'danger', text: 'Offline' },
  connecting: { tone: 'muted', text: 'Connecting' },
};

export function LiveBadge({ state }: { state: DisplayState }) {
  const l = LABELS[state];
  return <Pill tone={l.tone}>{l.text}</Pill>;
}
