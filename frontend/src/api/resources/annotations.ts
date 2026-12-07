import type { ApiTransport } from '../ipc';
import type { Annotation } from '../types';
import { query } from '../client';

export function createAnnotationsResource(api: ApiTransport) {
  return {
    list(itemId: number, signal?: AbortSignal) { return api.request<Annotation[]>(`/annotations${query({ item_id: itemId })}`, { signal }); },
    create(input: { item_id: number; page?: number | null; highlight?: string | null; comment?: string | null }, signal?: AbortSignal) { return api.request<Annotation>('/annotations', { method: 'POST', body: input, signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/annotations/${id}`, { method: 'DELETE', signal }); }
  };
}
