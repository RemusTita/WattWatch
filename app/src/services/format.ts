// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Number and time formatting used across the screens (en-GB style).

/** 3120 -> "3,120" (no Intl dependency, so it behaves the same on every engine). */
export function thousands(n: number, decimals = 0): string {
  const fixed = Math.abs(n).toFixed(decimals);
  const [int, frac] = fixed.split('.');
  const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  return `${n < 0 ? '-' : ''}${grouped}${frac ? `.${frac}` : ''}`;
}

export function watts(w: number): string {
  return thousands(Math.round(w));
}

export function gbp(pounds: number, decimals = 2): string {
  return `£${thousands(pounds, decimals)}`;
}

export function fixed(n: number, decimals: number): string {
  return n.toFixed(decimals);
}

const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
export const MONTH_NAMES = [
  'January', 'February', 'March', 'April', 'May', 'June',
  'July', 'August', 'September', 'October', 'November', 'December',
];

/** "Thu 15 Oct" in the device's local time. */
export function shortDate(d: Date): string {
  return `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}`;
}

export function weekday(d: Date): string {
  return DAYS[d.getDay()];
}

/** "18:06" */
export function clock(d: Date): string {
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

/** "2 s ago", "4 min ago", "3 h ago" */
export function ago(fromMs: number, nowMs: number): string {
  const s = Math.max(0, Math.round((nowMs - fromMs) / 1000));
  if (s < 60) return `${s} s ago`;
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  return `${Math.round(m / 60)} h ago`;
}

/** "4 min", "52 min", "1 h 5 min" */
export function duration(ms: number): string {
  const m = Math.max(1, Math.round(ms / 60_000));
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  return m % 60 ? `${h} h ${m % 60} min` : `${h} h`;
}

/** Evenly spaced clock labels from `from` to `to`, the last one "now". */
export function timeLabels(from: number, to: number, count = 5): string[] {
  return Array.from({ length: count }, (_, i) =>
    i === count - 1 ? 'now' : clock(new Date(from + ((to - from) * i) / (count - 1))),
  );
}
