// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// HTTP client for the WattWatch backend. Adds the bearer token, validates every
// response with zod, and reports a 401 so the app can sign the user out.
import type { z } from 'zod';

import { errorSchema } from './schemas';

export class ApiError extends Error {
  constructor(
    public readonly status: number,
    public readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

export type ApiClientOptions = {
  baseUrl: () => string;
  token: () => string | null;
  onUnauthorized?: () => void;
  fetchImpl?: typeof fetch;
  timeoutMs?: number;
};

type RequestOptions = { method?: string; body?: unknown; signal?: AbortSignal };

export class ApiClient {
  constructor(private readonly options: ApiClientOptions) {}

  get baseUrl(): string {
    return this.options.baseUrl();
  }

  async request<S extends z.ZodType>(
    path: string,
    schema: S,
    { method = 'GET', body, signal }: RequestOptions = {},
  ): Promise<z.infer<S>> {
    const headers: Record<string, string> = { Accept: 'application/json' };
    const token = this.options.token();
    if (token) headers.Authorization = `Bearer ${token}`;
    if (body !== undefined) headers['Content-Type'] = 'application/json';

    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), this.options.timeoutMs ?? 10_000);
    signal?.addEventListener('abort', () => controller.abort());

    let res: Response;
    try {
      res = await (this.options.fetchImpl ?? fetch)(`${this.baseUrl}/api/v1${path}`, {
        method,
        headers,
        body: body === undefined ? undefined : JSON.stringify(body),
        signal: controller.signal,
      });
    } catch {
      throw new ApiError(0, 'network', `Cannot reach ${this.baseUrl}`);
    } finally {
      clearTimeout(timer);
    }

    const json: unknown = await res.json().catch(() => null);
    if (!res.ok) {
      const parsed = errorSchema.safeParse(json);
      const code = parsed.success ? parsed.data.error.code : 'http_error';
      const message = parsed.success ? parsed.data.error.message : `HTTP ${res.status}`;
      // Only a rejected session clears the token; wrong credentials at sign-in do not.
      if (res.status === 401 && code === 'unauthorized') this.options.onUnauthorized?.();
      throw new ApiError(res.status, code, message);
    }
    const parsed = schema.safeParse(json);
    if (!parsed.success) {
      throw new ApiError(res.status, 'invalid_response', `Unexpected response from ${path}`);
    }
    return parsed.data;
  }

  get<S extends z.ZodType>(path: string, schema: S) {
    return this.request(path, schema);
  }

  post<S extends z.ZodType>(path: string, schema: S, body: unknown = {}) {
    return this.request(path, schema, { method: 'POST', body });
  }

  put<S extends z.ZodType>(path: string, schema: S, body: unknown) {
    return this.request(path, schema, { method: 'PUT', body });
  }

  delete<S extends z.ZodType>(path: string, schema: S) {
    return this.request(path, schema, { method: 'DELETE' });
  }
}
