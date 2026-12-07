import type { ApiTransport } from '../ipc';
import type { Tag } from '../types';

export function createTagsResource(api: ApiTransport) {
  return {
    list(signal?: AbortSignal) { return api.request<Tag[]>('/tags', { signal }); },
    create(name: string, signal?: AbortSignal) { return api.request<Tag>('/tags', { method: 'POST', body: { name }, signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/tags/${id}`, { method: 'DELETE', signal }); },
    addToItem(itemId: number, tagId: number, signal?: AbortSignal) { return api.request<{ status: string }>(`/items/${itemId}/tags/${tagId}`, { method: 'POST', body: {}, signal }); },
    removeFromItem(itemId: number, tagId: number, signal?: AbortSignal) { return api.request<null>(`/items/${itemId}/tags/${tagId}`, { method: 'DELETE', signal }); }
  };
}
