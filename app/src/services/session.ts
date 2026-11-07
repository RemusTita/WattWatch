// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// The app has one session at a time, so the token, the server address and the
// API client are module-level singletons. React state in AuthProvider mirrors
// them for rendering; the API client reads the live values on every request.
import { ApiClient } from './api';
import { DEFAULT_SERVER } from './config';

export const session = {
  token: null as string | null,
  baseUrl: DEFAULT_SERVER,
  onUnauthorized: () => {},
};

export const api = new ApiClient({
  baseUrl: () => session.baseUrl,
  token: () => session.token,
  onUnauthorized: () => session.onUnauthorized(),
});
