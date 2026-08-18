import type { ApiClient } from '../client';
import type { HealthResponse, SchemaDescriptor } from '../types';

export function createHealthResource(api: ApiClient) {
  return {
    health(signal?: AbortSignal) { return api.request<HealthResponse>('/health', { signal, timeoutMs: 5_000 }); },
    schema(signal?: AbortSignal) { return api.request<SchemaDescriptor>('/schema', { signal }); },
    metrics(signal?: AbortSignal) { return api.request<string>('/metrics', { signal }); }
  };
}
