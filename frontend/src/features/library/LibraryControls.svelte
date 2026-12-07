<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import type { Collection, Tag } from '../../api/types';
import { libraryColumnDefinitions, MAX_LIBRARY_COLUMN_WIDTH, type LibraryColumnId } from '../../state/libraryView.svelte';
  import type { LibraryFilters } from './query';

  interface Props {
    columns: LibraryColumnId[];
    widths: Record<LibraryColumnId, number>;
    filters: LibraryFilters;
    collections: Collection[];
    tags: Tag[];
    documentTypes: string[];
    oncolumn: (id: LibraryColumnId, visible: boolean) => void;
    onwidth: (id: LibraryColumnId, width: number) => void;
    onfilters: (filters: LibraryFilters) => void;
    onresetcolumns: () => void;
  }

  let { columns, widths, filters, collections, tags, documentTypes, oncolumn, onwidth, onfilters, onresetcolumns }: Props = $props();
  let expanded = $state(false);
  let section = $state<'columns' | 'filters'>('columns');
  let draft = $state<LibraryFilters>({});

  const activeFilterCount = $derived(Object.values(filters).filter((value) => value !== undefined && value !== '' && value !== false).length);

  function toggle(): void {
    expanded = !expanded;
    if (expanded) draft = { ...filters };
  }

  function updateText(key: 'document_type' | 'author' | 'tag', value: string): void {
    draft = { ...draft, [key]: value || undefined };
  }

  function updateNumber(key: 'year_min' | 'year_max', value: string): void {
    const parsed = value.trim() ? Number(value) : undefined;
    draft = { ...draft, [key]: parsed !== undefined && Number.isFinite(parsed) ? parsed : undefined };
  }

  function applyFilters(): void {
    onfilters({ ...draft });
    expanded = false;
  }

  function clearFilters(): void {
    draft = {};
    onfilters({});
    expanded = false;
  }
</script>

<div class="library-controls">
  <button class="btn ghost control-trigger" type="button" aria-expanded={expanded} aria-controls="library-controls-panel" onclick={toggle}>
    <Icon name="columns" size={14} />
    <span class="desktop-only">Columns & filters</span>
    {#if activeFilterCount}<span class="control-count" aria-label={`${activeFilterCount} active filter${activeFilterCount === 1 ? '' : 's'}`}>{activeFilterCount}</span>{/if}
  </button>

  {#if expanded}
    <div id="library-controls-panel" class="controls-panel" role="dialog" aria-label="Library columns and filters">
      <div class="controls-tabs" role="tablist" aria-label="Library controls">
        <button class:active={section === 'columns'} type="button" role="tab" aria-selected={section === 'columns'} onclick={() => section = 'columns'}>Columns</button>
        <button class:active={section === 'filters'} type="button" role="tab" aria-selected={section === 'filters'} onclick={() => section = 'filters'}>Filters{#if activeFilterCount} <span>({activeFilterCount})</span>{/if}</button>
      </div>

      {#if section === 'columns'}
        <div class="control-section" role="tabpanel">
          <p class="control-note">Choose what stays visible in the table. Widths are saved in this browser.</p>
          {#each libraryColumnDefinitions as column (column.id)}
            <div class="column-setting">
              <label><input type="checkbox" checked={columns.includes(column.id)} onchange={(event) => oncolumn(column.id, (event.currentTarget as HTMLInputElement).checked)} /> {column.label}</label>
            <input class="width-range" type="range" min={column.minWidth} max={MAX_LIBRARY_COLUMN_WIDTH} step="4" value={widths[column.id]} aria-label={`${column.label} column width`} oninput={(event) => onwidth(column.id, Number((event.currentTarget as HTMLInputElement).value))} />
            </div>
          {/each}
          <button class="btn" type="button" onclick={onresetcolumns}>Reset columns</button>
        </div>
      {:else}
        <div class="control-section" role="tabpanel">
          <div class="field"><label for="library-type-filter">Type</label><select id="library-type-filter" value={draft.document_type ?? ''} onchange={(event) => updateText('document_type', (event.currentTarget as HTMLSelectElement).value)}><option value="">All types</option>{#each documentTypes as type}<option value={type}>{type.replaceAll('-', ' ')}</option>{/each}</select></div>
          <div class="field"><label for="library-author-filter">Author contains</label><input id="library-author-filter" value={draft.author ?? ''} placeholder="Any author" oninput={(event) => updateText('author', (event.currentTarget as HTMLInputElement).value)} /></div>
          <div class="field-row"><div class="field"><label for="library-year-min">Year from</label><input id="library-year-min" type="number" value={draft.year_min ?? ''} oninput={(event) => updateNumber('year_min', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="library-year-max">Year to</label><input id="library-year-max" type="number" value={draft.year_max ?? ''} oninput={(event) => updateNumber('year_max', (event.currentTarget as HTMLInputElement).value)} /></div></div>
          <div class="field"><label for="library-tag-filter">Tag</label><select id="library-tag-filter" value={draft.tag ?? ''} onchange={(event) => updateText('tag', (event.currentTarget as HTMLSelectElement).value)}><option value="">All tags</option>{#each tags as tag (tag.id)}<option value={tag.name}>{tag.name}</option>{/each}</select></div>
          <div class="field"><label for="library-collection-filter">Collection</label><select id="library-collection-filter" value={draft.collection_id ?? ''} onchange={(event) => { const value = (event.currentTarget as HTMLSelectElement).value; draft = { ...draft, collection_id: value ? Number(value) : undefined }; }}><option value="">All collections</option>{#each collections as collection (collection.id)}<option value={collection.id}>{collection.name}</option>{/each}</select></div>
          <label class="check-row"><input type="checkbox" checked={draft.starred === true} onchange={(event) => draft = { ...draft, starred: (event.currentTarget as HTMLInputElement).checked || undefined }} /> Starred only</label>
          <div class="control-actions"><button class="btn" type="button" onclick={clearFilters}>Clear</button><button class="btn primary" type="button" onclick={applyFilters}>Apply filters</button></div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .library-controls { position: relative; flex: 0 0 auto; }
  .control-trigger { white-space: nowrap; }
  .control-count { min-width: 17px; display: inline-grid; place-items: center; border-radius: 999px; background: var(--accent); color: white; font: 600 .61rem var(--font-mono); padding: 2px 4px; }
  .controls-panel { position: absolute; z-index: 40; top: calc(100% + 6px); right: 0; width: min(360px, calc(100vw - 24px)); max-height: min(650px, calc(100vh - 110px)); overflow: auto; border: 1px solid var(--rule); border-radius: var(--radius-md); background: var(--surface-raised); padding: 10px; box-shadow: var(--shadow-float); }
  .controls-tabs { display: flex; gap: 3px; border-bottom: 1px solid var(--rule); margin: -10px -10px 12px; padding: 7px 10px 0; }
  .controls-tabs button { border: 0; border-bottom: 2px solid transparent; background: transparent; padding: 7px 8px 8px; color: var(--ink-muted); font: 600 .7rem var(--font-sans); }
  .controls-tabs button.active { border-bottom-color: var(--accent); color: var(--accent); }
  .control-section { display: grid; gap: 8px; }
  .control-note { margin: 0 0 3px; color: var(--ink-muted); font: .69rem/1.4 var(--font-sans); }
  .column-setting { display: grid; grid-template-columns: minmax(0, 1fr) minmax(105px, 1fr); gap: 8px; align-items: center; }
  .column-setting label, .check-row { color: var(--ink-soft); font: .75rem var(--font-sans); }
  .width-range { width: 100%; accent-color: var(--accent); }
  .control-section .field { margin: 0; }
  .control-section .field-row { gap: 7px; }
  .control-actions { display: flex; justify-content: end; gap: 7px; margin-top: 2px; }
  .check-row { display: flex; align-items: center; gap: 7px; }
  @media (max-width: 660px) { .controls-panel { position: fixed; top: auto; right: 8px; bottom: calc(var(--status-h) + 8px); width: min(360px, calc(100vw - 16px)); } }
</style>
