// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
import { useEffect, useState } from 'react';

/** The current time, refreshed every `everyMs`, for "updated 2 s ago" labels. */
export function useNow(everyMs = 1000): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), everyMs);
    return () => clearInterval(t);
  }, [everyMs]);
  return now;
}
