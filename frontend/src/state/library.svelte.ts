import type { TothApi } from '../api';
import { errorMessage } from '../api/errors';
import type { ItemSummary, LibraryQuery, LibrarySortField } from '../api/types';

const STORAGE_KEY = 'toth.library-query';
const DEFAULT_QUERY: LibraryQuery = { limit: 100, sort: 'id', direction: 'asc' };
const SORT_FIELDS: LibrarySortField[] = ['title', 'author', 'year', 'document_type', 'journal', 'publisher', 'created_at', 'updated_at', 'id'];

export function createLibraryState(api: TothApi) {
  const persistedQuery = readPersistedQuery();
  const state = $state({
    items: [] as ItemSummary[],
    totalCount: 0,
    nextCursor: '',
    hasMore: true,
    loading: false,
    error: '',
    loadedOnce: false,
    query: persistedQuery
  });
  let requestSerial = 0;
  let controller: AbortController | undefined;

  async function loadPage(reset = false): Promise<void> {
    if (state.loading && !reset) return;
    controller?.abort();
    controller = new AbortController();
    const serial = ++requestSerial;
    state.loading = true;
    state.error = '';
    try {
      const page = await api.items.listPage({ ...state.query, cursor: reset ? undefined : state.nextCursor || undefined }, controller.signal);
      if (serial !== requestSerial) return;
      state.items = reset ? page.items : appendUnique(state.items, page.items);
      state.totalCount = page.total_count !== undefined ? page.total_count : (reset ? page.items.length : state.totalCount);
      state.nextCursor = page.next_cursor ?? '';
      state.hasMore = page.has_more;
      state.loadedOnce = true;
    } catch (error: unknown) {
      if (!isAbortError(error) && serial === requestSerial) state.error = errorMessage(error);
    } finally {
      if (serial === requestSerial) state.loading = false;
    }
  }

  function replace(item: ItemSummary): void {
    if (state.query.starred !== undefined && state.query.starred !== item.starred) {
      remove(item.id);
      return;
    }
    state.items = state.items.map((candidate) => candidate.id === item.id ? item : candidate);
  }

  function remove(id: number): void {
    state.items = state.items.filter((item) => item.id !== id);
  }

  function setQuery(patch: Partial<LibraryQuery>): void {
    state.query = { ...state.query, ...patch, cursor: undefined };
    persistQuery(state.query);
  }

  function clearQuery(): void {
    state.query = { ...DEFAULT_QUERY };
    persistQuery(state.query);
  }

  return { state, loadPage, replace, remove, setQuery, clearQuery };
}

function persistQuery(query: LibraryQuery): void {
  if (typeof localStorage === 'undefined') return;
  const preferences = { ...query };
  delete preferences.cursor;
  localStorage.setItem(STORAGE_KEY, JSON.stringify(preferences));
}

function readPersistedQuery(): LibraryQuery {
  const fallback = { ...DEFAULT_QUERY };
  if (typeof localStorage === 'undefined') return fallback;
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return fallback;
    const value = JSON.parse(raw) as Record<string, unknown>;
    const query: LibraryQuery = { ...fallback };
    if (SORT_FIELDS.includes(value['sort'] as LibrarySortField)) query.sort = value['sort'] as LibrarySortField;
    if (value['direction'] === 'asc' || value['direction'] === 'desc') query.direction = value['direction'];
    for (const key of ['document_type', 'author', 'tag'] as const) {
      if (typeof value[key] === 'string' && value[key].trim()) query[key] = value[key].trim();
    }
    for (const key of ['year_min', 'year_max', 'collection_id'] as const) {
      if (typeof value[key] === 'number' && Number.isFinite(value[key])) query[key] = value[key];
    }
    if (typeof value['starred'] === 'boolean') query.starred = value['starred'];
    return query;
  } catch {
    return fallback;
  }
}

function appendUnique(current: ItemSummary[], next: ItemSummary[]): ItemSummary[] {
  const ids = new Set(current.map((item) => item.id));
  return [...current, ...next.filter((item) => !ids.has(item.id))];
}

function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}
