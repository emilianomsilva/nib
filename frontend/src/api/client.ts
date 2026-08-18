import { APIError } from './errors';
import type { ErrorResponse, JsonValue } from './types';

export const DEFAULT_MAX_UPLOAD_BYTES = 256 * 1024 * 1024;

function defaultBaseUrl(): string {
  if (typeof window !== 'undefined') {
    const protocol = window.location.protocol;
    const origin = window.location.origin;
    const hostname = window.location.hostname;
    const port = window.location.port;

    if (
      protocol === 'tauri:' ||
      origin.startsWith('tauri:') ||
      hostname === 'tauri.localhost' ||
      '__TAURI__' in window ||
      '__TAURI_INTERNALS__' in window ||
      port === '5173' ||
      port === '4173'
    ) {
      return 'http://127.0.0.1:8095/api';
    }

    if (port === '8095' || origin.includes(':8095')) {
      return '/api';
    }
  }
  return 'http://127.0.0.1:8095/api';
}

export interface RequestOptions extends Omit<RequestInit, 'body'> {
  body?: unknown;
  timeoutMs?: number;
  responseType?: 'auto' | 'json' | 'text' | 'blob';
}

export class ApiClient {
  readonly baseUrl: string;

  constructor(baseUrl = defaultBaseUrl()) {
    this.baseUrl = baseUrl.replace(/\/$/, '') || defaultBaseUrl();
  }

  url(path: string): string {
    return `${this.baseUrl}${path.startsWith('/') ? path : `/${path}`}`;
  }

  async request<T>(path: string, options: RequestOptions = {}): Promise<T> {
    const { body, timeoutMs = 30_000, signal: externalSignal, responseType = 'auto', ...requestInit } = options;
    const headers = new Headers(requestInit.headers);
    const isForm = typeof FormData !== 'undefined' && body instanceof FormData;
    const isBodyInit = body instanceof Blob || body instanceof ArrayBuffer || body instanceof URLSearchParams || typeof body === 'string';
    if (body !== undefined && !isForm && !isBodyInit && !headers.has('Content-Type')) {
      headers.set('Content-Type', 'application/json');
    }

    let requestBody: BodyInit | undefined;
    if (body !== undefined) {
      requestBody = isForm || isBodyInit ? body as BodyInit : JSON.stringify(body);
    }

    const controller = new AbortController();
    const timeout = globalThis.setTimeout(() => controller.abort('timeout'), timeoutMs);
    const abortFromCaller = () => controller.abort(externalSignal?.reason);
    if (externalSignal) {
      if (externalSignal.aborted) abortFromCaller();
      else externalSignal.addEventListener('abort', abortFromCaller, { once: true });
    }

    try {
      const response = await fetch(this.url(path), {
        ...requestInit,
        body: requestBody,
        headers,
        signal: controller.signal
      });
      const contentType = response.headers.get('content-type') ?? '';
      const payload: unknown = response.status === 204
        ? null
        : responseType === 'blob'
          ? await response.blob()
          : responseType === 'text'
            ? await response.text()
            : responseType === 'json' || contentType.includes('json')
              ? await response.json()
              : await response.text();
      if (!response.ok) {
        const errorPayload = isErrorResponse(payload) ? payload : undefined;
		throw new APIError(
		  errorPayload?.message ?? (response.status === 413 ? 'Upload exceeds the configured maximum file size' : `Toth API returned HTTP ${response.status}`),
          response.status,
          errorPayload
        );
      }
      return payload as T;
    } catch (error: unknown) {
      if (error instanceof APIError) throw error;
      if (error instanceof DOMException && error.name === 'AbortError') {
        if (externalSignal?.aborted) throw error;
        throw new APIError(`Request timed out after ${Math.round(timeoutMs / 1000)} seconds`, 0, { code: 'TIMEOUT', message: 'Request timed out' });
      }
      if (error instanceof TypeError) {
        throw new APIError(`Cannot reach the Toth API at ${this.baseUrl}`, 0, { code: 'NETWORK_ERROR', message: error.message });
      }
      throw error;
    } finally {
      globalThis.clearTimeout(timeout);
      externalSignal?.removeEventListener('abort', abortFromCaller);
    }
  }

  requestBlob(path: string, options: Omit<RequestOptions, 'responseType'> = {}): Promise<Blob> {
    return this.request<Blob>(path, { ...options, responseType: 'blob' });
  }
}

function isErrorResponse(value: unknown): value is ErrorResponse {
  if (typeof value !== 'object' || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return typeof candidate['code'] === 'string' && typeof candidate['message'] === 'string';
}

export function query(params: Record<string, string | number | boolean | null | undefined>): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== null && value !== '') search.set(key, String(value));
  }
  const encoded = search.toString();
  return encoded ? `?${encoded}` : '';
}
