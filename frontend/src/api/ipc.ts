import { invoke } from '@tauri-apps/api/core';
import { APIError } from './errors';
import type { ErrorResponse, JsonValue } from './types';

export interface RequestOptions extends Omit<RequestInit, 'body'> {
  body?: unknown;
  timeoutMs?: number;
  responseType?: 'auto' | 'json' | 'text' | 'blob';
}

export interface ApiTransport {
  request<T>(path: string, options?: RequestOptions): Promise<T>;
}

export function pickDesktopFolders(): Promise<string[]> {
  return invoke<string[]>('pick_folders');
}

export function pickDesktopFiles(): Promise<string[]> {
  return invoke<string[]>('pick_files');
}

interface BridgeResponse {
  ok: boolean;
  data?: JsonValue;
  status?: number;
  code?: string;
  message?: string;
}

async function fileToBase64(file: File): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = '';
  const CHUNK = 0x8000;
  for (let i = 0; i < bytes.length; i += CHUNK) {
    binary += String.fromCharCode(...bytes.subarray(i, i + CHUNK));
  }
  return btoa(binary);
}

/**
 * Desktop transport: routes every API call through a single Tauri `bridge`
 * command that dispatches directly to the in-process application service.
 * No localhost HTTP server is involved.
 */
export class IpcTransport implements ApiTransport {
  async request<T>(path: string, options: RequestOptions = {}): Promise<T> {
    const { body, signal } = options;
    if (signal?.aborted) {
      throw new APIError('Request aborted', 0, { code: 'ABORTED', message: 'Request aborted' });
    }

    let payload: unknown;
    if (body instanceof FormData) {
      const file = body.get('file');
      if (file instanceof File) {
        const fields: Record<string, string> = {};
        body.forEach((value, key) => {
          if (key !== 'file') fields[key] = String(value);
        });
        payload = { ...fields, filename: file.name, content_b64: await fileToBase64(file) };
      } else {
        payload = {};
      }
    } else if (body !== undefined) {
      payload = body;
    }

    const response = await invoke<BridgeResponse>('bridge', {
      method: options.method ?? 'GET',
      path,
      body: payload ?? null
    });
    if (!response.ok) {
      const errorPayload: ErrorResponse = {
        code: response.code ?? 'INTERNAL_ERROR',
        message: response.message ?? 'Unknown Nib error',
      };
      throw new APIError(response.message ?? 'Unknown Nib error', response.status ?? 0, errorPayload);
    }
    if (options.responseType === 'blob') {
      if (typeof response.data !== 'string') throw new APIError('Desktop backup response was not base64 encoded');
      const binary = atob(response.data);
      const bytes = Uint8Array.from(binary, (character) => character.charCodeAt(0));
      return new Blob([bytes], { type: 'application/octet-stream' }) as T;
    }
    return response.data as T;
  }
}
