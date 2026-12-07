import { describe, expect, it, vi } from 'vitest';
import type { NibApi } from '../src/api';
import { createLibraryState } from '../src/state/library.svelte';
import { createLibraryViewState } from '../src/state/libraryView.svelte';
import { itemFixture } from './fixtures';

describe('library state', () => {
  it('uses the cursor query for filtered sorted pages and appends the next cursor', async () => {
    localStorage.removeItem('nib.library-query');
    const api = {
      items: {
        listPage: vi.fn()
          .mockResolvedValueOnce({ items: [itemFixture({ id: 7 })], next_cursor: 'cursor-1', has_more: true })
          .mockResolvedValueOnce({ items: [itemFixture({ id: 8, title: 'Second reference' })], has_more: false })
      }
    };
    const library = createLibraryState(api as unknown as NibApi);

    library.setQuery({ sort: 'title', direction: 'desc', document_type: 'book', author: 'ada', year_min: 2000, starred: true });
    await library.loadPage(true);
    await library.loadPage(false);

    expect(api.items.listPage).toHaveBeenNthCalledWith(1, {
      limit: 100,
      sort: 'title',
      direction: 'desc',
      document_type: 'book',
      author: 'ada',
      year_min: 2000,
      starred: true,
      cursor: undefined
    }, expect.any(AbortSignal));
    expect(api.items.listPage).toHaveBeenNthCalledWith(2, expect.objectContaining({ cursor: 'cursor-1' }), expect.any(AbortSignal));
    expect(library.state.items.map((item) => item.id)).toEqual([7, 8]);
    expect(library.state.hasMore).toBe(false);
  });

  it('removes an updated item that no longer matches a starred filter', async () => {
    localStorage.removeItem('nib.library-query');
    const api = { items: { listPage: vi.fn().mockResolvedValue({ items: [itemFixture()], has_more: false }) } };
    const library = createLibraryState(api as unknown as NibApi);
    await library.loadPage(true);
    library.setQuery({ starred: true });
    library.replace(itemFixture({ starred: false }));
    expect(library.state.items).toEqual([]);
  });

  it('persists sort and filter preferences without persisting the cursor', () => {
    localStorage.removeItem('nib.library-query');
    const api = { items: { listPage: vi.fn() } };
    const first = createLibraryState(api as unknown as NibApi);
    first.setQuery({ sort: 'title', direction: 'desc', document_type: 'book', starred: true, cursor: 'not-persisted' });

    const second = createLibraryState(api as unknown as NibApi);
    expect(second.state.query).toMatchObject({ sort: 'title', direction: 'desc', document_type: 'book', starred: true });
    expect(second.state.query.cursor).toBeUndefined();
  });

  it('persists visible columns and widths in browser-local storage', () => {
    localStorage.removeItem('nib.library-view');
    const first = createLibraryViewState();
    first.setColumnVisible('doi', true);
    first.setColumnWidth('doi', 280);
    first.setColumnWidth('doi', 900);
    first.setColumnWidth('year', 1);

    const second = createLibraryViewState();
    expect(second.state.visibleColumns).toContain('doi');
    expect(second.state.widths.doi).toBe(640);
    expect(second.state.widths.year).toBe(64);
  });
});
