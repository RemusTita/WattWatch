// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Session state for the whole app. The token lives in a ref (sent as
// `Authorization: Bearer` on every request) and, if "keep me signed in" is
// ticked, in secure storage. Any 401 from a protected route clears it and
// the root layout's guard returns the user to sign-in.
import { type QueryKey, useQuery, useQueryClient, type UseQueryOptions } from '@tanstack/react-query';
import { createContext, type ReactNode, useContext, useEffect, useState } from 'react';

import { type ApiClient, ApiError } from './api';
import { DEFAULT_SERVER, normaliseServerUrl } from './config';
import { type Me, meSchema, okSchema, type Session, sessionSchema } from './schemas';
import { api, session } from './session';
import { storage } from './storage';

const KEYS = { token: 'wattwatch.token', server: 'wattwatch.server', user: 'wattwatch.user' } as const;

export type AuthStatus = 'loading' | 'signedOut' | 'signedIn';

type AuthContextValue = {
  status: AuthStatus;
  serverUrl: string;
  user: Me | null;
  api: ApiClient;
  /** Current token, for the WebSocket auth message. */
  token: () => string | null;
  setServerUrl: (input: string) => void;
  signIn: (username: string, password: string, remember: boolean) => Promise<void>;
  /** Signs in with a session returned by registration. */
  acceptSession: (session: Session, remember: boolean) => Promise<void>;
  signOut: () => Promise<void>;
};

const AuthContext = createContext<AuthContextValue | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient();
  const [status, setStatus] = useState<AuthStatus>('loading');
  const [serverUrl, setServer] = useState(session.baseUrl);
  const [user, setUser] = useState<Me | null>(null);

  const clearSession = async () => {
    session.token = null;
    setUser(null);
    setStatus('signedOut');
    queryClient.clear();
    await Promise.all([storage.remove(KEYS.token), storage.remove(KEYS.user)]);
  };

  // Any 401 from a protected route signs the user out.
  useEffect(() => {
    session.onUnauthorized = () => {
      session.token = null;
      setUser(null);
      setStatus('signedOut');
      queryClient.clear();
      void storage.remove(KEYS.token);
      void storage.remove(KEYS.user);
    };
    return () => {
      session.onUnauthorized = () => {};
    };
  }, [queryClient]);

  const setServerUrl = (input: string) => {
    let url = DEFAULT_SERVER;
    try {
      url = normaliseServerUrl(input);
    } catch {
      // Keep the default while the user is still typing.
    }
    session.baseUrl = url;
    setServer(url);
  };

  // Restore a saved session on start. If the server cannot be reached, stay
  // signed in with the cached user so the app still opens offline.
  useEffect(() => {
    let cancelled = false;
    (async () => {
      const [savedServer, savedToken, savedUser] = await Promise.all([
        storage.get(KEYS.server),
        storage.get(KEYS.token),
        storage.get(KEYS.user),
      ]);
      if (savedServer) {
        session.baseUrl = savedServer;
        if (!cancelled) setServer(savedServer);
      }
      if (!savedToken) {
        if (!cancelled) setStatus('signedOut');
        return;
      }
      session.token = savedToken;
      try {
        const me = await api.get('/auth/me', meSchema);
        if (cancelled) return;
        setUser(me);
        setStatus('signedIn');
        await storage.set(KEYS.user, JSON.stringify(me));
      } catch (e) {
        if (cancelled) return;
        const cached = savedUser ? meSchema.safeParse(JSON.parse(savedUser)) : null;
        if (e instanceof ApiError && e.status === 0 && cached?.success) {
          setUser(cached.data);
          setStatus('signedIn');
        } else {
          session.token = null;
          setStatus('signedOut');
          await Promise.all([storage.remove(KEYS.token), storage.remove(KEYS.user)]);
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const acceptSession = async (s: Session, remember: boolean) => {
    const me: Me = { ...s.user, session_expires_at: s.expires_at };
    session.token = s.token;
    setUser(me);
    setStatus('signedIn');
    await storage.set(KEYS.server, session.baseUrl);
    if (remember) {
      await Promise.all([storage.set(KEYS.token, s.token), storage.set(KEYS.user, JSON.stringify(me))]);
    } else {
      await Promise.all([storage.remove(KEYS.token), storage.remove(KEYS.user)]);
    }
  };

  const signIn = async (username: string, password: string, remember: boolean) => {
    const s = await api.post('/auth/login', sessionSchema, { username: username.trim(), password });
    await acceptSession(s, remember);
  };

  const signOut = async () => {
    try {
      await api.post('/auth/logout', okSchema);
    } catch {
      // Signing out locally still works when the server is unreachable.
    }
    await clearSession();
  };

  const value: AuthContextValue = {
    status,
    serverUrl,
    user,
    api,
    token: () => session.token,
    setServerUrl,
    signIn,
    acceptSession,
    signOut,
  };
  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error('useAuth must be used inside AuthProvider');
  return ctx;
}

export function useApi(): ApiClient {
  return useAuth().api;
}

/** Whole days until the session expires. */
export function daysLeft(expiresAt: string, now = Date.now()): number {
  return Math.max(0, Math.floor((Date.parse(expiresAt) - now) / 86_400_000));
}

/**
 * `useQuery` that only runs once signed in, so screens mounted while a saved
 * session is being restored do not send requests without a token.
 */
export function useAuthedQuery<T>(options: UseQueryOptions<T, Error, T, QueryKey>) {
  const { status } = useAuth();
  return useQuery({ ...options, enabled: status === 'signedIn' && (options.enabled ?? true) });
}
