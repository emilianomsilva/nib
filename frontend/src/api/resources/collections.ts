import type { ApiTransport } from '../ipc';
import type { Collection, CollectionInput } from '../types';

export function createCollectionsResource(api: ApiTransport) {
  return {
    list(signal?: AbortSignal) { return api.request<Collection[]>('/collections', { signal }); },
    get(id: number, signal?: AbortSignal) { return api.request<Collection>(`/collections/${id}`, { signal }); },
    create(input: CollectionInput, signal?: AbortSignal) { return api.request<Collection>('/collections', { method: 'POST', body: input, signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/collections/${id}`, { method: 'DELETE', signal }); },
    itemCollections(itemId: number, signal?: AbortSignal) { return api.request<Collection[]>(`/items/${itemId}/collections`, { signal }); },
    add(collectionId: number, itemId: number, signal?: AbortSignal) { return api.request<{ status: string }>(`/collections/${collectionId}/items/${itemId}`, { method: 'POST', body: {}, signal }); },
    removeItem(collectionId: number, itemId: number, signal?: AbortSignal) { return api.request<null>(`/collections/${collectionId}/items/${itemId}`, { method: 'DELETE', signal }); }
  };
}
