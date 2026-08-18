import { describe, expect, it } from 'vitest';
import { appendCursorPage } from '../src/api/pagination';

describe('cursor pagination', () => {
  it('appends only records that are not already in the working set', () => {
    const result = appendCursorPage(
      [{ id: 1, title: 'first' }, { id: 2, title: 'second' }],
      { items: [{ id: 2, title: 'updated second' }, { id: 3, title: 'third' }], nextAfter: 3, hasMore: false }
    );

    expect(result).toEqual([
      { id: 1, title: 'first' },
      { id: 2, title: 'second' },
      { id: 3, title: 'third' }
    ]);
  });
});
