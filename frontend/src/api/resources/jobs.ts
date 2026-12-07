import type { ApiTransport } from '../ipc';
import type { DedupCandidate, DedupResult, ItemSummary, Job } from '../types';

export function createJobsResource(api: ApiTransport) {
  return {
    list(signal?: AbortSignal) { return api.request<Job[]>('/jobs', { signal }); },
    get(id: number, signal?: AbortSignal) { return api.request<Job>(`/jobs/${id}`, { signal }); },
    retry(id: number, signal?: AbortSignal) { return api.request<Job>(`/jobs/${id}/retry`, { method: 'POST', body: {}, signal }); },
    duplicates(signal?: AbortSignal) { return api.request<DedupCandidate[]>('/dedup/candidates', { signal }); },
    merge(primaryItemId: number, duplicateItemId: number, signal?: AbortSignal) { return api.request<ItemSummary>('/dedup/merge', { method: 'POST', body: { primary_item_id: primaryItemId, duplicate_item_id: duplicateItemId }, signal }); },
    autoDedup(signal?: AbortSignal) { return api.request<DedupResult>('/dedup/auto', { method: 'POST', body: {}, signal, timeoutMs: 10 * 60_000 }); }
  };
}
