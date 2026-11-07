// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Backend address handling. The user can type "wattwatch.local", "192.168.1.20:8080"
// or a full URL; everything is normalised to "http://host:port".

const DEFAULT_PORT = 8080;

export const DEFAULT_SERVER = process.env.EXPO_PUBLIC_API_URL ?? `http://localhost:${DEFAULT_PORT}`;

export function normaliseServerUrl(input: string): string {
  let value = input.trim().replace(/\/+$/, '');
  if (!value) return DEFAULT_SERVER;
  if (!/^https?:\/\//i.test(value)) value = `http://${value}`;
  const url = new URL(value);
  if (!url.port && url.protocol === 'http:' && !/:\d+$/.test(value)) {
    url.port = String(DEFAULT_PORT);
  }
  return `${url.protocol}//${url.host}`;
}

/** Host and port for display ("wattwatch.local", without the default port). */
export function displayServer(baseUrl: string): string {
  try {
    const url = new URL(baseUrl);
    return url.port === String(DEFAULT_PORT) ? url.hostname : url.host;
  } catch {
    return baseUrl;
  }
}

export function websocketUrl(baseUrl: string): string {
  return `${baseUrl.replace(/^http/i, 'ws')}/api/v1/ws`;
}
