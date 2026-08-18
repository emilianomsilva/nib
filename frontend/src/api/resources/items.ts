import type { ApiClient } from '../client';
import { query } from '../client';
import type { CanonicalMetadata, ItemInput, ItemSummary, LibraryPage, LibraryQuery, MetadataUpdateResponse } from '../types';

export function createItemsResource(api: ApiClient) {
  return {
    listPage(request: LibraryQuery = {}, signal?: AbortSignal) {
      return api.request<LibraryPage>(`/items/page${query(request as Record<string, string | number | boolean | null | undefined>)}`, { signal });
    },
    get(id: number, signal?: AbortSignal) {
      return api.request<ItemSummary>(`/items/${id}`, { signal });
    },
    create(input: ItemInput, signal?: AbortSignal) {
      return api.request<ItemSummary>('/items', { method: 'POST', body: input, signal });
    },
    update(id: number, input: Partial<ItemInput>, version: number, signal?: AbortSignal) {
      return api.request<ItemSummary>(`/items/${id}`, {
        method: 'PUT',
        body: { ...input, expected_version: version },
        headers: { 'If-Match': String(version) },
        signal
      });
    },
    remove(id: number, signal?: AbortSignal) {
      return api.request<null>(`/items/${id}`, { method: 'DELETE', signal });
    },
    metadata(id: number, signal?: AbortSignal) {
      return api.request<CanonicalMetadata>(`/items/${id}/metadata`, { signal });
    },
    updateMetadata(id: number, metadata: CanonicalMetadata, version: number, signal?: AbortSignal) {
      return api.request<MetadataUpdateResponse>(`/items/${id}/metadata`, {
        method: 'PUT',
        body: { metadata, expected_version: version },
        headers: { 'If-Match': String(version) },
        signal
      });
    }
  };
}
