import type { ApiTransport } from '../ipc';
import type { Note } from '../types';
import { query } from '../client';

export function createNotesResource(api: ApiTransport) {
  return {
    list(itemId: number, signal?: AbortSignal) { return api.request<Note[]>(`/notes${query({ item_id: itemId })}`, { signal }); },
    get(id: number, signal?: AbortSignal) { return api.request<Note>(`/notes/${id}`, { signal }); },
    create(itemId: number, content: string, signal?: AbortSignal) { return api.request<Note>('/notes', { method: 'POST', body: { item_id: itemId, content }, signal }); },
    update(id: number, content: string, signal?: AbortSignal) { return api.request<Note>(`/notes/${id}`, { method: 'PUT', body: { content }, signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/notes/${id}`, { method: 'DELETE', signal }); }
  };
}
