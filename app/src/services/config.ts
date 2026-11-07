// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Backend address handling. The user can type "wattwatch.local", "192.168.1.20:8080"
// or a full URL; everything is normalised to "http://host:port".

import Constants from 'expo-constants';

const DEFAULT_PORT = 8080;

// "localhost" only works on the computer running the backend. Elsewhere, swap
// it for the host we can see, keeping the backend port:
// - in a browser opened by IP (http://192.168.0.40:8081), the page's host;
// - in Expo Go, the host of the dev server the app was loaded from
//   (hostUri "192.168.0.40:8081"), which is the computer running the backend.
function defaultServer(): string {
  const configured = process.env.EXPO_PUBLIC_API_URL ?? `http://localhost:${DEFAULT_PORT}`;
  const devHost = Constants.expoConfig?.hostUri?.replace(/:\d+$/, '');
  const host = globalThis.location?.hostname || devHost;
  if (!host) return configured;
  // Plain string work: React Native's URL does not support changing parts.
  return configured.replace(/^(https?:\/\/)(localhost|127\.0\.0\.1)(?=[:/]|$)/i, `$1${host}`);
}

export const DEFAULT_SERVER = defaultServer();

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
