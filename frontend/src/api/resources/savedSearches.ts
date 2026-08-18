import type { ApiClient } from '../client';
import type { SavedSearch, SearchQuery } from '../types';

export function createSavedSearchesResource(api: ApiClient) {
  return {
    list(signal?: AbortSignal) { return api.request<SavedSearch[]>('/saved-searches', { signal }); },
    create(name: string, query: SearchQuery, signal?: AbortSignal) { return api.request<SavedSearch>('/saved-searches', { method: 'POST', body: { name, query }, signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/saved-searches/${id}`, { method: 'DELETE', signal }); }
  };
}
