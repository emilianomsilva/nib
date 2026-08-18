<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import { authorsLabel, formatDate, titleCase } from '../../lib/formatting';
  import type { ItemSummary } from '../../api/types';
  import type { LibraryColumnId } from '../../state/libraryView.svelte';

  interface Props {
    item: ItemSummary;
    columns: LibraryColumnId[];
    gridTemplate: string;
    minWidth: number;
    selected: boolean;
    batchSelected: boolean;
    top: number;
    rowHeight: number;
    onselect: (id: number) => void;
    onopen?: (id: number) => void;
    ontoggle: (id: number, selected: boolean) => void;
    onstar: (item: ItemSummary) => void;
    onnavigate?: (id: number, direction: -1 | 1) => void;
  }
  let { item, columns, gridTemplate, minWidth, selected, batchSelected, top, rowHeight, onselect, onopen = () => {}, ontoggle, onstar, onnavigate = () => {} }: Props = $props();

  function openRow(event: MouseEvent): void {
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (target?.closest('button, input')) return;
    onselect(item.id);
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      onnavigate(item.id, event.key === 'ArrowDown' ? 1 : -1);
      return;
    }
    if (event.key === 'Enter') {
      event.preventDefault();
      onopen(item.id);
      return;
    }
    if (event.key === ' ') {
      event.preventDefault();
      onselect(item.id);
    }
  }

  function doubleClick(event: MouseEvent): void {
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (target?.closest('button, input')) return;
    onopen(item.id);
  }
</script>

<div data-item-id={item.id} class:selected class:batch-selected={batchSelected} class="paper-row" role="button" tabindex="0" style={`top:${top}px;height:${rowHeight}px;grid-template-columns:${gridTemplate};min-width:${minWidth}px`} onclick={openRow} ondblclick={doubleClick} onkeydown={keydown} aria-label={`Open ${item.title}`}>
  <div class="row-leading">
    <label class="batch-check-label" aria-label={`Select ${item.title}`}>
      <input class="batch-check" type="checkbox" checked={batchSelected} onchange={(event) => ontoggle(item.id, (event.currentTarget as HTMLInputElement).checked)} onclick={(event) => event.stopPropagation()} />
    </label>
    <button class:on={item.starred} class="star-btn" type="button" aria-label={item.starred ? 'Unstar reference' : 'Star reference'} onclick={(event) => { event.stopPropagation(); onstar(item); }}><Icon name="star" size={15} /></button>
  </div>
  {#each columns as column (column)}
    {#if column === 'title'}<div class="paper-title"><strong>{item.title || 'Untitled reference'}</strong></div>
    {:else if column === 'authors'}<div class="cell">{authorsLabel(item.authors)}</div>
    {:else if column === 'year'}<div class="cell mono">{item.year ?? '—'}</div>
    {:else if column === 'type'}<div class="cell"><span class="type-chip">{titleCase(item.document_type || 'other')}</span></div>
    {:else if column === 'journal'}<div class="cell">{item.journal || '—'}</div>
    {:else if column === 'tags'}<div class="cell tags-cell">{#each item.tags.slice(0, 2) as tag}<span class="tag">{tag}</span>{/each}{#if item.tags.length > 2}<span class="muted">+{item.tags.length - 2}</span>{/if}</div>
    {:else if column === 'doi'}<div class="cell mono">{item.doi || '—'}</div>
    {:else if column === 'publisher'}<div class="cell">{item.publisher || '—'}</div>
    {:else if column === 'created'}<div class="cell">{formatDate(item.created_at)}</div>
    {:else if column === 'updated'}<div class="cell">{formatDate(item.updated_at)}</div>
    {/if}
  {/each}
</div>

<style>
  .paper-row { position: absolute; left: 0; right: 0; display: grid; align-items: center; gap: 8px; padding: 0 12px; border-bottom: 1px solid var(--rule-soft); background: var(--surface); cursor: default; user-select: none; }
  .paper-row:hover { background: var(--surface-hover); }
  .paper-row.selected { background: var(--surface-selected); box-shadow: inset 3px 0 0 var(--accent); }
  .paper-row.batch-selected { background: color-mix(in srgb, var(--accent-soft) 58%, var(--surface)); }
  .row-leading { display: flex; align-items: center; gap: 2px; }
  .batch-check-label { width: 24px; height: 24px; display: grid; place-items: center; cursor: pointer; }
  .batch-check { width: 14px; height: 14px; accent-color: var(--accent); }
  .star-btn { width: 26px; height: 26px; display: grid; place-items: center; border: 0; border-radius: 50%; background: transparent; color: var(--ink-muted); }
  .star-btn:hover, .star-btn.on { color: var(--accent); background: var(--bg-subtle); }
  .paper-title, .cell { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .paper-title strong { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: .88rem; line-height: 1.25; font-weight: 650; }
  .cell { color: var(--ink-soft); font-size: .78rem; }
  .cell.mono { font-size: .7rem; }
  .tags-cell { display: flex; align-items: center; gap: 4px; }
  .type-chip { display: inline-flex; max-width: 100%; overflow: hidden; border: 1px solid var(--rule); border-radius: 999px; background: var(--bg-subtle); padding: 2px 7px; color: var(--ink-soft); font: .67rem var(--font-sans); text-overflow: ellipsis; white-space: nowrap; }
</style>
