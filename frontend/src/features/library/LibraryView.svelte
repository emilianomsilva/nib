<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import EmptyState from '../../components/shared/EmptyState.svelte';
  import type { ItemSummary, LibrarySortField } from '../../api/types';
  import { libraryColumnDefinitions, MAX_LIBRARY_COLUMN_WIDTH, type LibraryColumnDefinition, type LibraryColumnId } from '../../state/libraryView.svelte';
  import LibraryRow from './LibraryRow.svelte';

  interface Props {
    items: ItemSummary[];
    columns: LibraryColumnId[];
    widths: Record<LibraryColumnId, number>;
    selectedId: number | null;
    selectedIds: number[];
    loading: boolean;
    error: string;
    hasMore: boolean;
    view: 'table' | 'cards';
    rowDensity: 'comfortable' | 'compact';
    sort: LibrarySortField;
    direction: 'asc' | 'desc';
    onselect: (id: number) => void;
    onopen: (id: number) => void;
    ontoggle: (id: number, selected: boolean) => void;
    onstar: (item: ItemSummary) => void;
    onloadmore: () => void;
    onretry: () => void;
    onadd: () => void;
    onsort: (field: LibrarySortField) => void;
    onwidth: (id: LibraryColumnId, width: number) => void;
  }

  interface ResizeState {
    column: LibraryColumnId;
    pointerId: number;
    startX: number;
    startWidth: number;
  }

  let { items, columns, widths, selectedId, selectedIds, loading, error, hasMore, view, rowDensity, sort, direction, onselect, onopen, ontoggle, onstar, onloadmore, onretry, onadd, onsort, onwidth }: Props = $props();
  let viewport = $state<HTMLDivElement | undefined>();
  let cardViewport = $state<HTMLDivElement | undefined>();
  let viewportHeight = $state(680);
  let cardViewportHeight = $state(680);
  let cardViewportWidth = $state(1000);
  let scrollTop = $state(0);
  let scrollLeft = $state(0);
  let cardScrollTop = $state(0);
  let resizeState = $state<ResizeState | null>(null);
  const rowHeight = $derived(rowDensity === 'compact' ? 56 : 68);
  const overscan = 8;
  const start = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  const end = $derived(Math.min(items.length, Math.ceil((scrollTop + viewportHeight) / rowHeight) + overscan));
  const visible = $derived(items.slice(start, end));
  const totalHeight = $derived(items.length * rowHeight);
  const cardRowHeight = 185;
  const cardColumns = $derived(Math.max(1, Math.floor((cardViewportWidth + 10) / 270)));
  const cardStartRow = $derived(Math.max(0, Math.floor(cardScrollTop / cardRowHeight) - 2));
  const cardEndRow = $derived(Math.min(Math.ceil(items.length / cardColumns), Math.ceil((cardScrollTop + cardViewportHeight) / cardRowHeight) + 2));
  const cardVisible = $derived(items.slice(cardStartRow * cardColumns, cardEndRow * cardColumns));
  const cardTotalHeight = $derived(Math.ceil(items.length / cardColumns) * cardRowHeight);
  const selectionSet = $derived(new Set(selectedIds));
  const gridTemplate = $derived(`74px ${columns.map((column) => `${widths[column]}px`).join(' ')}`);
  const minWidth = $derived(74 + columns.reduce((total, column) => total + (widths[column] ?? 120), 0) + (columns.length + 1) * 8 + 24);

  $effect(() => {
    const table = viewport;
    const cards = cardViewport;
    if (!table && !cards) return;
    const updateSize = () => {
      viewportHeight = table?.clientHeight || viewportHeight;
      cardViewportHeight = cards?.clientHeight || cardViewportHeight;
      cardViewportWidth = cards?.clientWidth || cardViewportWidth;
    };
    updateSize();
    const observer = new ResizeObserver(updateSize);
    if (table) observer.observe(table);
    if (cards) observer.observe(cards);
    return () => observer.disconnect();
  });

  function scroll(event: Event): void {
    const target = event.currentTarget as HTMLDivElement;
    scrollTop = target.scrollTop;
    scrollLeft = target.scrollLeft;
    if (hasMore && target.scrollTop + target.clientHeight >= target.scrollHeight - rowHeight * 12) onloadmore();
  }

  function cardScroll(event: Event): void {
    const target = event.currentTarget as HTMLDivElement;
    cardScrollTop = target.scrollTop;
    if (hasMore && target.scrollTop + target.clientHeight >= target.scrollHeight - cardRowHeight * 2) onloadmore();
  }

  function toggleAllVisible(event: Event): void {
    const checked = (event.currentTarget as HTMLInputElement).checked;
    for (const item of visible) ontoggle(item.id, checked);
  }

  function navigateRow(id: number, delta: -1 | 1): void {
    const currentIndex = items.findIndex((item) => item.id === id);
    const target = currentIndex >= 0 ? items[currentIndex + delta] : undefined;
    if (!target) {
      if (delta === 1 && hasMore) onloadmore();
      return;
    }
    onselect(target.id);
    requestAnimationFrame(() => {
      const row = viewport?.querySelector<HTMLElement>(`[data-item-id="${target.id}"]`);
      row?.scrollIntoView({ block: 'nearest' });
      row?.focus({ preventScroll: true });
    });
  }

  function isSelected(id: number): boolean { return selectionSet.has(id); }
  function headingSort(column: LibraryColumnId): LibrarySortField | undefined { return libraryColumnDefinitions.find((definition) => definition.id === column)?.sort; }
  function columnLabel(column: LibraryColumnId): string { return libraryColumnDefinitions.find((definition) => definition.id === column)?.label ?? column; }
  function columnDefinition(column: LibraryColumnId): LibraryColumnDefinition {
    return libraryColumnDefinitions.find((definition) => definition.id === column) ?? { id: column, label: column, width: 120, minWidth: 80 };
  }

  function beginResize(event: PointerEvent, column: LibraryColumnId): void {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    resizeState = {
      column,
      pointerId: event.pointerId,
      startX: event.clientX,
      startWidth: widths[column] ?? columnDefinition(column).width
    };
  }

  function moveResize(event: PointerEvent): void {
    if (!resizeState || event.pointerId !== resizeState.pointerId) return;
    event.preventDefault();
    onwidth(resizeState.column, resizeState.startWidth + event.clientX - resizeState.startX);
  }

  function endResize(event: PointerEvent): void {
    if (!resizeState || event.pointerId !== resizeState.pointerId) return;
    const handle = event.currentTarget as HTMLElement;
    if (handle.hasPointerCapture(event.pointerId)) handle.releasePointerCapture(event.pointerId);
    resizeState = null;
  }

  function resizeKeydown(event: KeyboardEvent, column: LibraryColumnId): void {
    const definition = columnDefinition(column);
    const current = widths[column] ?? definition.width;
    let next: number | undefined;
    if (event.key === 'ArrowLeft') next = current - 8;
    if (event.key === 'ArrowRight') next = current + 8;
    if (event.key === 'Home') next = definition.minWidth;
    if (event.key === 'End') next = MAX_LIBRARY_COLUMN_WIDTH;
    if (next === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    onwidth(column, next);
  }
</script>

{#if error}
  <div class="library-error"><div class="error-box">{error}</div><button class="btn" type="button" onclick={onretry}>Try again</button></div>
{:else if !loading && items.length === 0}
  <EmptyState title="No references in this view" message="The backend returned no records for the current workspace." actionLabel="Add reference" onaction={onadd} />
{:else if view === 'cards'}
  <div bind:this={cardViewport} class="card-grid" aria-label="Reference cards" onscroll={cardScroll}>
    <div class="card-canvas" style={`height:${cardTotalHeight}px`}>
    {#each cardVisible as item, offset (item.id)}
      {@const absoluteIndex = cardStartRow * cardColumns + offset}
      {@const cardColumn = absoluteIndex % cardColumns}
      {@const cardLeft = (cardColumn / cardColumns) * 100}
      {@const cardWidth = 100 / cardColumns}
      <div class:selected={selectedId === item.id} class:batch-selected={isSelected(item.id)} class="paper-card" tabindex="0" role="button" aria-label={`Open ${item.title}`} ondblclick={(event) => { const target = event.target instanceof HTMLElement ? event.target : null; if (!target?.closest('input, .star-btn')) onopen(item.id); }} onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); onopen(item.id); } }} style={`top:${Math.floor(absoluteIndex / cardColumns) * cardRowHeight + 5}px;left:${cardLeft}%;width:calc(${cardWidth}% - 10px);height:${cardRowHeight - 10}px`}>
        <div class="card-leading"><input type="checkbox" checked={isSelected(item.id)} aria-label={`Select ${item.title}`} onchange={(event) => ontoggle(item.id, (event.currentTarget as HTMLInputElement).checked)} /><button class:on={item.starred} class="star-btn" type="button" aria-label="Toggle star" onclick={() => onstar(item)}><Icon name="star" size={15} /></button><h3><button class="card-open" type="button" onclick={() => onselect(item.id)}>{item.title}</button></h3></div>
        <div class="meta">{item.authors.join(', ') || 'Unknown author'}</div>
        <div class="meta">{item.year ?? 'Year unknown'} · {item.journal || 'Unpublished'}</div>
        <div class="tags">{#each item.tags.slice(0, 4) as tag}<span class="tag">{tag}</span>{/each}</div>
      </div>
    {/each}
    </div>
    {#if hasMore}<button class="btn load-more" type="button" onclick={onloadmore} disabled={loading}>{#if loading}<Spinner />{:else}Load more references{/if}</button>{/if}
  </div>
{:else}
   <section class:resizing={resizeState !== null} class="table-region" aria-label="Reference library">
     <div class="table-head-viewport">
       <div class="table-head" style={`grid-template-columns:${gridTemplate};min-width:${minWidth}px;transform:translateX(-${scrollLeft}px)`}>
         <label class="select-visible"><input type="checkbox" checked={visible.length > 0 && visible.every((item) => isSelected(item.id))} aria-label="Select visible references" onchange={toggleAllVisible} /> <span class="sr-only">Select visible</span></label>
         {#each columns as column (column)}
           {@const sortable = headingSort(column)}
           {#if sortable}
             <div class="sort-heading" class:sorted={sort === sortable} role="columnheader" aria-sort={sort === sortable ? direction === 'asc' ? 'ascending' : 'descending' : 'none'}>
               <button class="sort-button" type="button" aria-label={`Sort by ${columnLabel(column)} ${sort === sortable && direction === 'asc' ? 'descending' : 'ascending'}`} onclick={() => onsort(sortable)}>
                 <span>{columnLabel(column)}</span>{#if sort === sortable}<span aria-hidden="true">{direction === 'asc' ? '↑' : '↓'}</span>{/if}
               </button>
               <button type="button" class="column-resizer" aria-label={`Resize ${columnLabel(column)} column, currently ${widths[column]} pixels`} onpointerdown={(event) => beginResize(event, column)} onpointermove={moveResize} onpointerup={endResize} onpointercancel={endResize} onkeydown={(event) => resizeKeydown(event, column)}></button>
             </div>
           {:else}
             <div class="plain-heading" role="columnheader">
               <span class="heading-label">{columnLabel(column)}</span>
               <button type="button" class="column-resizer" aria-label={`Resize ${columnLabel(column)} column, currently ${widths[column]} pixels`} onpointerdown={(event) => beginResize(event, column)} onpointermove={moveResize} onpointerup={endResize} onpointercancel={endResize} onkeydown={(event) => resizeKeydown(event, column)}></button>
             </div>
           {/if}
         {/each}
       </div>
     </div>
    <div bind:this={viewport} class="library-viewport" role="region" aria-label="Scrollable reference list" onscroll={scroll}>
      <div class="virtual-canvas" style={`height:${totalHeight}px;min-width:${minWidth}px`}>
        {#each visible as item, offset (item.id)}
          <LibraryRow {item} {columns} {gridTemplate} {minWidth} top={(start + offset) * rowHeight} {rowHeight} selected={selectedId === item.id} batchSelected={isSelected(item.id)} {onselect} {onopen} {ontoggle} {onstar} onnavigate={navigateRow} />
        {/each}
      </div>
      {#if loading}<div class="viewport-loading"><Spinner /> Loading page…</div>{/if}
    </div>
  </section>
{/if}

<style>
  .table-region { position: relative; min-height: 0; height: 100%; overflow: hidden; }
  .table-head-viewport { height: 31px; overflow: hidden; border-bottom: 1px solid var(--rule); background: var(--bg-subtle); }
  .table-head { height: 31px; display: grid; align-items: center; gap: 8px; padding: 0 12px; color: var(--ink-muted); font: 600 .63rem/1 var(--font-sans); letter-spacing: .075em; text-transform: uppercase; }
  .select-visible { display: flex; align-items: center; justify-content: center; }
  .plain-heading, .sort-heading { position: relative; min-width: 0; white-space: nowrap; }
  .plain-heading { display: flex; align-items: center; }
  .heading-label, .sort-heading .sort-button { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sort-heading { display: flex; align-items: center; }
  .sort-heading .sort-button { width: 100%; display: flex; align-items: center; justify-content: space-between; gap: 4px; border: 0; background: transparent; padding: 0 8px 0 0; color: inherit; font: inherit; letter-spacing: inherit; text-align: left; text-transform: inherit; }
  .sort-heading:hover, .sort-heading.sorted { color: var(--accent); }
  .column-resizer { position: absolute; z-index: 2; top: -1px; right: -5px; bottom: -1px; width: 10px; border: 0; background: transparent; padding: 0; cursor: col-resize; touch-action: none; }
  .column-resizer::after { content: ''; position: absolute; top: 7px; bottom: 7px; left: 4px; width: 1px; background: transparent; }
  .column-resizer:hover::after, .column-resizer:focus-visible::after { background: var(--accent); }
  .table-region.resizing, .table-region.resizing * { cursor: col-resize !important; user-select: none; }
  .library-viewport { position: absolute; inset: 31px 0 0; overflow: auto; contain: strict; scrollbar-width: thin; }
  .virtual-canvas { position: relative; }
  .viewport-loading { position: sticky; bottom: 12px; width: max-content; display: flex; align-items: center; gap: 7px; margin: -34px auto 12px; border: 1px solid var(--rule); border-radius: 999px; background: var(--surface-raised); padding: 6px 10px; color: var(--ink-soft); font: .72rem var(--font-sans); box-shadow: var(--shadow-float); }
  .library-error { display: flex; align-items: start; gap: 10px; padding: 18px; }
  .library-error .error-box { flex: 1; }
  .card-grid { position: relative; height: 100%; overflow: auto; padding: 0 5px 14px; }
  .card-canvas { position: relative; min-width: 260px; }
  .paper-card { position: absolute; min-height: 165px; display: flex; flex-direction: column; gap: 8px; border: 1px solid var(--rule); border-radius: var(--radius-md); background: var(--surface-raised); padding: 14px; box-shadow: 0 1px 0 rgb(0 0 0 / 2%); }
  .paper-card:hover { border-color: var(--accent-line); }
  .paper-card.selected { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  .paper-card.batch-selected { background: color-mix(in srgb, var(--accent-soft) 55%, var(--surface-raised)); }
  .card-leading { display: grid; grid-template-columns: auto auto minmax(0, 1fr); align-items: start; gap: 5px; }
  .card-leading h3 { min-width: 0; margin: 0; font-size: .98rem; line-height: 1.25; }
  .card-open { display: block; max-width: 100%; overflow: hidden; border: 0; background: transparent; padding: 0; color: inherit; font: inherit; text-align: left; text-overflow: ellipsis; }
  .card-open:hover { color: var(--accent); }
  .paper-card .meta { color: var(--ink-soft); font: .77rem var(--font-sans); }
  .paper-card .tags { margin-top: auto; display: flex; flex-wrap: wrap; gap: 5px; }
  .star-btn { border: 0; background: transparent; color: var(--ink-muted); }
  .star-btn.on { color: var(--accent); }
  .load-more { display: flex; margin: 10px auto 4px; }
</style>
