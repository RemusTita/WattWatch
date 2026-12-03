import { StatusLine } from './ui';
import type { ServerCheck } from '@/services/useServerCheck';

export function ServerStatus({ check, prefix }: { check: ServerCheck; prefix?: string }) {
  const lead = prefix ? `${prefix} · ` : '';
  if (check.state === 'checking') return <StatusLine tone="muted">{lead}Checking connection…</StatusLine>;
  if (check.state === 'error') return <StatusLine tone="bad">{lead}Cannot reach the server</StatusLine>;
  return (
    <StatusLine tone="good">
      {prefix ? `${prefix} · connected · ${check.latencyMs} ms` : `Connected · ${check.latencyMs} ms · backend v${check.version}`}
    </StatusLine>
  );
}
