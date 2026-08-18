import { describe, expect, it, vi } from 'vitest';
import type { TothApi } from '../src/api';
import { createSearchState } from '../src/state/search.svelte';
import type { SearchResponse } from '../src/api/types';

describe('search state', () => {
  it('prevents an older response from replacing a newer query', async () => {
    const responses: Array<{ resolve: (response: SearchResponse) => void; query: string }> = [];
    const api = {
      search: {
        query: vi.fn((request: { query: string }) => new Promise<SearchResponse>((resolve) => {
          responses.push({ resolve, query: request.query });
        }))
      }
    };
    const search = createSearchState(api as unknown as TothApi);

    const older = search.execute('older');
    const newer = search.execute('newer');
    expect(responses.map((entry) => entry.query)).toEqual(['older', 'newer']);

    const newResponse: SearchResponse = { matches: [], total: 0, has_more: false, candidate_limited: false, limit: 80, offset: 0, page: { limit: 80, offset: 0 } };
    responses[1]?.resolve(newResponse);
    await newer;
    responses[0]?.resolve(newResponse);
    await older;

    expect(search.state.executedQuery).toBe('newer');
    expect(search.state.query).toBe('newer');
  });

  it('invalidates a pending response when the search input is cancelled', async () => {
    let resolveResponse: ((response: SearchResponse) => void) | undefined;
    const api = {
      search: {
        query: vi.fn(() => new Promise<SearchResponse>((resolve) => { resolveResponse = resolve; }))
      }
    };
    const search = createSearchState(api as unknown as TothApi);
    const request = search.execute('stale');
    search.cancel();
    resolveResponse?.({ matches: [], total: 0, has_more: false, candidate_limited: false, limit: 80, offset: 0, page: { limit: 80, offset: 0 } });
    await request;

    expect(search.state.results).toEqual([]);
    expect(search.state.executedQuery).toBe('');
  });
});
