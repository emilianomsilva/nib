import type { ApiTransport } from '../ipc';
import type { DatabaseRevisionResponse, HealthResponse, SchemaDescriptor } from '../types';

export function createHealthResource(api: ApiTransport) {
  return {
    health(signal?: AbortSignal) { return api.request<HealthResponse>('/health', { signal, timeoutMs: 5_000 }); },
    schema(signal?: AbortSignal) { return api.request<SchemaDescriptor>('/schema', { signal }); },
    metrics(signal?: AbortSignal) { return api.request<string>('/metrics', { signal }); },
    databaseRevision(signal?: AbortSignal) { return api.request<DatabaseRevisionResponse>('/database/revision', { signal, timeoutMs: 5_000 }); }
  };
}
