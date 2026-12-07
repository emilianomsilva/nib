import type { ErrorResponse, JsonValue } from './types';

export type APIErrorKind =
  | 'network'
  | 'timeout'
  | 'validation'
  | 'payload-too-large'
  | 'not-found'
  | 'conflict'
  | 'unsupported'
  | 'server'
  | 'unknown';

export class APIError extends Error {
  readonly status: number;
  readonly code: string;
  readonly details: JsonValue | undefined;
  readonly kind: APIErrorKind;
  readonly payload: ErrorResponse | undefined;

  constructor(message: string, status = 0, payload?: ErrorResponse, kind?: APIErrorKind) {
    super(message);
    this.name = 'APIError';
    this.status = status;
    this.code = payload?.code ?? '';
    this.details = payload?.details;
    this.payload = payload;
    this.kind = kind ?? classifyError(status, payload?.code ?? '');
  }
}

export function isAPIError(error: unknown): error is APIError {
  return error instanceof APIError;
}

export function errorMessage(error: unknown): string {
  if (isAPIError(error)) return error.message;
  if (error instanceof Error) return error.message;
  return 'Unexpected error';
}

export function classifyError(status: number, code: string): APIErrorKind {
  if (status === 0 && code === 'TIMEOUT') return 'timeout';
  if (status === 0) return 'network';
  if (status === 400 || code === 'INVALID_INPUT') return 'validation';
  if (status === 413 || code === 'PAYLOAD_TOO_LARGE') return 'payload-too-large';
  if (status === 404 || code === 'NOT_FOUND') return 'not-found';
  if (status === 409 || code === 'VERSION_CONFLICT') return 'conflict';
  if (status === 501 || code === 'NOT_SUPPORTED') return 'unsupported';
  if (status >= 500) return 'server';
  return 'unknown';
}
