<script lang="ts">
  import Icon from '../components/primitives/Icon.svelte';
  import type { Collection, SavedSearch, Tag } from '../api/types';
  import type { WorkspaceMode } from '../state/workspace.svelte';

  interface Props {
    mode: WorkspaceMode;
    collections: Collection[];
    tags: Tag[];
    savedSearches: SavedSearch[];
    selectedCollectionId: number | null;
    selectedTagName: string | null;
    onmode: (mode: WorkspaceMode) => void;
    oncollection: (collection: Collection) => void;
    ontag: (tag: Tag) => void;
    onsavedsearch: (saved: SavedSearch) => void;
    onnewcollection: () => void;
    onremovecollection: (collection: Collection) => void;
    onnewtag: () => void;
    onremovetag: (tag: Tag) => void;
    onsavedsearches: () => void;
  }

  let { mode, collections, tags, savedSearches, selectedCollectionId, selectedTagName, onmode, oncollection, ontag, onsavedsearch, onnewcollection, onremovecollection, onnewtag, onremovetag, onsavedsearches }: Props = $props();

  interface CollectionRow { collection: Collection; depth: number; }

  const collectionRows = $derived(flattenCollections(collections));

  function flattenCollections(input: Collection[]): CollectionRow[] {
    const children = new Map<number | null, Collection[]>();
    for (const collection of input) {
      const siblings = children.get(collection.parent_id) ?? [];
      siblings.push(collection);
      children.set(collection.parent_id, siblings);
    }
    const rows: CollectionRow[] = [];
    const visited = new Set<number>();
    const visit = (parent: number | null, depth: number): void => {
      for (const collection of children.get(parent) ?? []) {
        if (visited.has(collection.id)) continue;
        visited.add(collection.id);
        rows.push({ collection, depth });
        visit(collection.id, depth + 1);
      }
    };
    visit(null, 0);
    for (const collection of input) {
      if (!visited.has(collection.id)) {
        visited.add(collection.id);
        rows.push({ collection, depth: 0 });
        visit(collection.id, 1);
      }
    }
    return rows;
  }
</script>

<aside class="sidebar-inner">
  <div class="sidebar-scroll">
    <section class="nav-section">
      <div class="nav-heading"><span>Library</span><span class="muted">{collections.length} collections</span></div>
      <button class:active={mode === 'library' && selectedCollectionId === null && selectedTagName === null} class="nav-item" type="button" onclick={() => onmode('library')}><Icon name="library" size={15} /> <span>All documents</span></button>
      <button class:active={mode === 'search'} class="nav-item" type="button" onclick={() => onmode('search')}><Icon name="search" size={15} /> <span>Search results</span></button>
    </section>

    <section class="nav-section">
      <div class="nav-heading"><span>Collections</span><button class="btn icon ghost" type="button" aria-label="Create collection" onclick={onnewcollection}><Icon name="plus" size={13} /></button></div>
      {#if collections.length}
        <div class="collection-tree" role="tree" aria-label="Collections">
          {#each collectionRows as row (row.collection.id)}
            <div class="collection-entry" style={`padding-left:${8 + row.depth * 14}px`}>
              <button class:active={selectedCollectionId === row.collection.id} class="nav-item" role="treeitem" aria-level={row.depth + 1} aria-selected={selectedCollectionId === row.collection.id} type="button" onclick={() => oncollection(row.collection)}><Icon name="folder" size={14} /><span class="truncate">{row.collection.name}</span></button>
              <button class="btn icon ghost danger collection-remove" type="button" aria-label={`Delete collection ${row.collection.name}`} onclick={(event) => { event.stopPropagation(); onremovecollection(row.collection); }}><Icon name="trash" size={12} /></button>
            </div>
          {/each}
        </div>
      {:else}
        <p class="nav-empty">No collections yet.</p>
      {/if}
    </section>

    <section class="nav-section">
      <div class="nav-heading"><span>Tags</span><button class="btn icon ghost" type="button" aria-label="Create tag" onclick={onnewtag}><Icon name="plus" size={13} /></button></div>
      {#if tags.length}
        {#each tags.slice(0, 40) as tag (tag.id)}
          <div class="tag-entry"><button class:active={selectedTagName === tag.name} class="nav-item" type="button" onclick={() => ontag(tag)}><span class="tag-dot"></span><span class="truncate">{tag.name}</span></button><button class="btn icon ghost danger tag-remove" type="button" aria-label={`Delete tag ${tag.name}`} onclick={(event) => { event.stopPropagation(); onremovetag(tag); }}><Icon name="trash" size={12} /></button></div>
        {/each}
        {#if tags.length > 40}<p class="nav-empty">Showing first 40 tags.</p>{/if}
      {:else}
        <p class="nav-empty">No tags yet.</p>
      {/if}
    </section>

    <section class="nav-section">
      <div class="nav-heading"><span>Saved searches</span><button class="btn icon ghost" type="button" aria-label="Manage saved searches" onclick={onsavedsearches}><Icon name="settings" size={13} /></button></div>
      {#if savedSearches.length}
        {#each savedSearches as saved (saved.id)}
          <button class="nav-item" type="button" onclick={() => onsavedsearch(saved)}><Icon name="bookmark" size={14} /><span class="truncate">{saved.name}</span></button>
        {/each}
      {:else}
        <p class="nav-empty">Save a query from Search options.</p>
      {/if}
    </section>
  </div>
  <div class="sidebar-foot"><span class="muted">Local-first workspace</span><span class="mono">/api</span></div>
</aside>

<style>
  .sidebar-inner { height: 100%; display: grid; grid-template-rows: minmax(0, 1fr) auto; }
  .sidebar-scroll { overflow: auto; padding: 13px 9px; }
  .nav-section + .nav-section { margin-top: 20px; }
  .nav-heading { min-height: 25px; display: flex; align-items: center; justify-content: space-between; padding: 0 7px; color: var(--ink-muted); font: 600 .65rem var(--font-sans); letter-spacing: .08em; text-transform: uppercase; }
  .nav-heading .muted { font: .6rem var(--font-mono); letter-spacing: 0; text-transform: none; }
  .nav-item { width: 100%; min-height: 31px; display: flex; align-items: center; gap: 8px; border: 0; border-radius: var(--radius-sm); background: transparent; padding: 5px 8px; text-align: left; color: var(--ink-soft); font-size: .84rem; }
  .nav-item:hover { background: var(--surface-hover); color: var(--ink); }
  .nav-item.active { background: var(--surface-selected); color: var(--accent-strong); font-weight: 600; }
  .nav-item :global(svg) { flex: 0 0 auto; }
  .collection-entry, .tag-entry { display: flex; align-items: center; gap: 2px; }
  .collection-entry .nav-item, .tag-entry .nav-item { min-width: 0; flex: 1; }
  .collection-remove, .tag-remove { flex: 0 0 auto; opacity: 0; }
  .collection-entry:hover .collection-remove, .tag-entry:hover .tag-remove, .collection-remove:focus-visible, .tag-remove:focus-visible { opacity: 1; }
  .tag-dot { width: 7px; height: 7px; flex: 0 0 auto; border-radius: 50%; background: var(--accent-line); }
  .nav-empty { margin: 4px 7px; color: var(--ink-muted); font: .7rem/1.4 var(--font-sans); }
  .sidebar-foot { display: flex; justify-content: space-between; gap: 8px; padding: 8px 10px; border-top: 1px solid var(--rule); font: .62rem var(--font-sans); }
</style>
