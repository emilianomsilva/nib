import type { TothApi } from '../api';
import { errorMessage } from '../api/errors';
import type { SearchFilter, SearchMatchResult, SearchScope } from '../api/types';

export function createSearchState(api: TothApi) {
  const state = $state({
    query: '',
    scope: 'both' as SearchScope,
    filter: {} as SearchFilter,
    results: [] as SearchMatchResult[],
    offset: 0,
    hasMore: false,
    candidateLimited: false,
    loading: false,
    error: '',
    executedQuery: ''
  });
  let controller: AbortController | undefined;
  let requestSerial = 0;

  async function execute(query = state.query, reset = true): Promise<void> {
    const normalized = query.trim();
    state.query = query;
    const serial = ++requestSerial;
    if (!normalized) {
      controller?.abort();
      controller = undefined;
      state.results = [];
      state.offset = 0;
      state.executedQuery = '';
      state.hasMore = false;
      state.candidateLimited = false;
      state.loading = false;
      state.error = '';
      return;
    }
    controller?.abort();
    controller = new AbortController();
    state.loading = true;
    state.error = '';
    const offset = reset ? 0 : state.offset;
    try {
      const response = await api.search.query({
        query: normalized,
        scope: state.scope,
        filter: state.filter,
        page: { limit: 80, offset }
      }, controller.signal);
      if (serial !== requestSerial) return;
      state.results = reset ? response.matches : [...state.results, ...response.matches];
      state.offset = response.offset + response.matches.length;
      state.hasMore = response.has_more;
      state.candidateLimited = response.candidate_limited;
      state.executedQuery = normalized;
    } catch (error: unknown) {
      if (!isAbortError(error) && serial === requestSerial) state.error = errorMessage(error);
    } finally {
      if (serial === requestSerial) state.loading = false;
    }
  }

  function setScope(scope: SearchScope): void { state.scope = scope; }
  function setFilter(filter: SearchFilter): void { state.filter = filter; }
  function cancel(): void {
    controller?.abort();
    controller = undefined;
    requestSerial += 1;
    state.loading = false;
    state.results = [];
    state.offset = 0;
    state.hasMore = false;
    state.candidateLimited = false;
    state.executedQuery = '';
    state.error = '';
  }
  function clear(): void { void execute(''); }

  return { state, execute, setScope, setFilter, cancel, clear };
}

function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}
