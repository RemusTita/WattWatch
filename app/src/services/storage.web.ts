// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Web token storage. Browsers have no secure store, so this is localStorage:
// readable by any script on the page, which is why the app has no
// third-party scripts (an XSS trade-off accepted for a home LAN app).
function safe<T>(fn: () => T, fallback: T): T {
  try {
    return fn();
  } catch {
    return fallback;
  }
}

export const storage = {
  get: async (key: string) => safe(() => window.localStorage.getItem(key), null),
  set: async (key: string, value: string) => safe(() => window.localStorage.setItem(key, value), undefined),
  remove: async (key: string) => safe(() => window.localStorage.removeItem(key), undefined),
};
