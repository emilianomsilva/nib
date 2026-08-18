import { fireEvent, render } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import LibraryRow from '../src/features/library/LibraryRow.svelte';
import { itemFixture } from './fixtures';

describe('LibraryRow', () => {
  it('opens the selected reference and keeps row actions typed', async () => {
    const onselect = vi.fn();
    const onopen = vi.fn();
    const ontoggle = vi.fn();
    const onstar = vi.fn();
    const { getByRole, getByText } = render(LibraryRow, {
      item: itemFixture(),
      columns: ['title', 'authors', 'journal', 'year', 'type', 'tags'],
      gridTemplate: '74px 320px 220px 190px 84px 160px 190px',
      minWidth: 900,
      selected: true,
      batchSelected: false,
      top: 0,
      rowHeight: 68,
      onselect,
      onopen,
      ontoggle,
      onstar
    });

    await fireEvent.click(getByText('A study of bounded interfaces'));
    expect(onselect).toHaveBeenCalledWith(7);

    const row = getByRole('button', { name: 'Open A study of bounded interfaces' });
    await fireEvent.keyDown(row, { key: 'Enter' });
    expect(onopen).toHaveBeenCalledWith(7);
    await fireEvent.dblClick(getByText('A study of bounded interfaces'));
    expect(onopen).toHaveBeenCalledTimes(2);

    await fireEvent.click(getByRole('button', { name: 'Star reference' }));
    expect(onstar).toHaveBeenCalledWith(expect.objectContaining({ id: 7 }));
  });
});
