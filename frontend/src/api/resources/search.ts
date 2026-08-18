import type { ApiClient } from '../client';
import type { SearchQuery, SearchResponse } from '../types';

export function createSearchResource(api: ApiClient) {
  return {
    query(request: SearchQuery, signal?: AbortSignal) {
      return api.request<SearchResponse>('/search', { method: 'POST', body: request, signal });
    },
    rebuild(signal?: AbortSignal) {
      return api.request<{ status: string; message: string }>('/search/rebuild', { method: 'POST', signal, timeoutMs: 10 * 60_000 });
    },
    reindex(signal?: AbortSignal) {
      return api.request<{ status: string; message: string }>('/search/reindex', { method: 'POST', signal, timeoutMs: 10 * 60_000 });
    }
  };
}
