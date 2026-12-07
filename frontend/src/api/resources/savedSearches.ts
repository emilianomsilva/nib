import type { ApiTransport } from '../ipc';
import type { SavedSearch, SearchQuery } from '../types';

export function createSavedSearchesResource(api: ApiTransport) {
  return {
    list(signal?: AbortSignal) { return api.request<SavedSearch[]>('/saved-searches', { signal }); },
    create(name: string, query: SearchQuery, signal?: AbortSignal) { return api.request<SavedSearch>('/saved-searches', { method: 'POST', body: { name, query }, signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/saved-searches/${id}`, { method: 'DELETE', signal }); }
  };
}
