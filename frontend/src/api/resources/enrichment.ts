import type { ApiTransport } from '../ipc';
import { query } from '../client';
import type { EnrichAllStats, EnrichmentApplyResponse, EnrichmentPreviewResponse, EnrichmentProvidersResponse, EnrichmentReport, EnrichLookupResponse } from '../types';

export function createEnrichmentResource(api: ApiTransport) {
  return {
    providers(signal?: AbortSignal) { return api.request<EnrichmentProvidersResponse>('/enrichment/providers', { signal }); },
    preview(itemId: number, provider = 'auto', signal?: AbortSignal) { return api.request<EnrichmentPreviewResponse>(`/items/${itemId}/enrichment/preview`, { method: 'POST', body: { provider }, signal, timeoutMs: 60_000 }); },
    apply(itemId: number, runId: number, fields: string[], version: number, forceLocked = false, signal?: AbortSignal) {
      return api.request<EnrichmentApplyResponse>(`/items/${itemId}/enrichment/apply`, { method: 'POST', body: { run_id: runId, fields, expected_version: version, force_locked: forceLocked }, signal, timeoutMs: 60_000 });
    },
    history(itemId: number, limit = 20, signal?: AbortSignal) { return api.request<EnrichmentReport[]>(`/items/${itemId}/enrichment/history${query({ limit })}`, { signal }); },
    lookup(doi: string, title: string, signal?: AbortSignal) { return api.request<EnrichLookupResponse>('/enrich', { method: 'POST', body: { doi, title }, signal, timeoutMs: 60_000 }); },
    enrichAll(signal?: AbortSignal) { return api.request<EnrichAllStats>('/enrich-all', { method: 'POST', signal, timeoutMs: 300_000 }); }
  };
}
