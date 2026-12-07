import type { ApiTransport } from '../ipc';
import type { CitationEdge } from '../types';
import { query } from '../client';

export function createCitationsResource(api: ApiTransport) {
  return {
    list(itemId: number, signal?: AbortSignal) { return api.request<CitationEdge[]>(`/citations${query({ item_id: itemId })}`, { signal }); },
    create(citingItemId: number, citedItemId: number, signal?: AbortSignal) { return api.request<CitationEdge>('/citations', { method: 'POST', body: { citing_item_id: citingItemId, cited_item_id: citedItemId }, signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/citations/${id}`, { method: 'DELETE', signal }); }
  };
}
