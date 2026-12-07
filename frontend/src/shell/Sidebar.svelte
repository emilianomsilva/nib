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
    ontrash: () => void;
    oncollection: (collection: Collection) => void;
    ontag: (tag: Tag) => void;
    onsavedsearch: (saved: SavedSearch) => void;
    onnewcollection: (parent?: Collection) => void;
    onremovecollection: (collection: Collection) => void;
    onnewtag: () => void;
    onremovetag: (tag: Tag) => void;
    onsavedsearches: () => void;
  }

  let { mode, collections, tags, savedSearches, selectedCollectionId, selectedTagName, onmode, ontrash, oncollection, ontag, onsavedsearch, onnewcollection, onremovecollection, onnewtag, onremovetag, onsavedsearches }: Props = $props();

  interface CollectionRow { collection: Collection; depth: number; hasChildren: boolean; }

  const EXPANDED_COLLECTIONS_KEY = 'nib.expandedCollections';

  function readExpandedCollections(): Set<number> {
    if (typeof localStorage === 'undefined') return new Set();
    try {
      const value: unknown = JSON.parse(localStorage.getItem(EXPANDED_COLLECTIONS_KEY) ?? '[]');
      return Array.isArray(value) ? new Set(value.filter((id): id is number => Number.isInteger(id) && id > 0)) : new Set();
    } catch {
      return new Set();
    }
  }

  let expandedIds = $state(readExpandedCollections());
  let focusedTreeId = $state<number | null>(null);
  let openCollectionMenuId = $state<number | null>(null);
  const collectionRows = $derived(flattenCollections(collections, expandedIds));

  function flattenCollections(input: Collection[], expanded: Set<number>): CollectionRow[] {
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
        const hasChildren = (children.get(collection.id)?.length ?? 0) > 0;
        rows.push({ collection, depth, hasChildren });
        if (expanded.has(collection.id)) visit(collection.id, depth + 1);
      }
    };
    visit(null, 0);
    for (const collection of input) {
      if (!visited.has(collection.id)) {
        visited.add(collection.id);
        const hasChildren = (children.get(collection.id)?.length ?? 0) > 0;
        rows.push({ collection, depth: 0, hasChildren });
        if (expanded.has(collection.id)) visit(collection.id, 1);
      }
    }
    return rows;
  }

  function toggleExpanded(id: number): void {
    const next = new Set(expandedIds);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    expandedIds = next;
    if (typeof localStorage !== 'undefined') localStorage.setItem(EXPANDED_COLLECTIONS_KEY, JSON.stringify([...next]));
  }

  function focusTreeItem(id: number): void {
    focusedTreeId = id;
    document.getElementById(`collection-${id}`)?.focus();
  }

  function handleCollectionKeydown(event: KeyboardEvent, row: CollectionRow): void {
    const index = collectionRows.findIndex((candidate) => candidate.collection.id === row.collection.id);
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const next = collectionRows[index + (event.key === 'ArrowDown' ? 1 : -1)];
      if (next) focusTreeItem(next.collection.id);
    } else if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      const target = event.key === 'Home' ? collectionRows[0] : collectionRows.at(-1);
      if (target) focusTreeItem(target.collection.id);
    } else if (event.key === 'ArrowRight' && row.hasChildren) {
      event.preventDefault();
      if (!expandedIds.has(row.collection.id)) toggleExpanded(row.collection.id);
      else {
        const firstChild = collectionRows.find((candidate) => candidate.collection.parent_id === row.collection.id);
        if (firstChild) focusTreeItem(firstChild.collection.id);
      }
    } else if (event.key === 'ArrowLeft') {
      event.preventDefault();
      if (expandedIds.has(row.collection.id)) toggleExpanded(row.collection.id);
      else if (row.collection.parent_id !== null) focusTreeItem(row.collection.parent_id);
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      oncollection(row.collection);
    }
  }

  // Keep the current collection reachable when it is nested inside a collapsed branch.
  $effect(() => {
    if (focusedTreeId !== null && !collectionRows.some((row) => row.collection.id === focusedTreeId)) focusedTreeId = collectionRows[0]?.collection.id ?? null;
    if (selectedCollectionId === null) return;
    let parentId = collections.find((collection) => collection.id === selectedCollectionId)?.parent_id ?? null;
    const next = new Set(expandedIds);
    const visited = new Set<number>();
    while (parentId !== null && !visited.has(parentId)) {
      visited.add(parentId);
      next.add(parentId);
      parentId = collections.find((collection) => collection.id === parentId)?.parent_id ?? null;
    }
    if (next.size !== expandedIds.size) {
      expandedIds = next;
      if (typeof localStorage !== 'undefined') localStorage.setItem(EXPANDED_COLLECTIONS_KEY, JSON.stringify([...next]));
    }
  });
</script>

<aside class="sidebar-inner">
  <div class="sidebar-scroll">
    <section class="nav-section">
      <div class="nav-heading"><span>Library</span><span class="muted">{collections.length} collections</span></div>
      <button class:active={mode === 'library' && selectedCollectionId === null && selectedTagName === null} class="nav-item" type="button" onclick={() => onmode('library')}><Icon name="library" size={15} /> <span>All documents</span></button>
      <button class:active={mode === 'search'} class="nav-item" type="button" onclick={() => onmode('search')}><Icon name="search" size={15} /> <span>Search results</span></button>
      <button class:active={mode === 'trash'} class="nav-item" type="button" onclick={ontrash}><Icon name="trash" size={15} /> <span>Trash</span></button>
    </section>

    <section class="nav-section">
      <div class="nav-heading"><span>Collections</span><button class="btn icon ghost" type="button" aria-label="Create collection" onclick={() => onnewcollection()}><Icon name="plus" size={13} /></button></div>
      {#if collections.length}
        <div class="collection-tree" role="tree" aria-label="Collections">
          {#each collectionRows as row, index (row.collection.id)}
            <div class="collection-entry" style={`padding-left:${8 + row.depth * 14}px`}>
              {#if row.hasChildren}
                <button class="tree-toggle btn icon ghost" type="button" aria-label={`${expandedIds.has(row.collection.id) ? 'Collapse' : 'Expand'} ${row.collection.name}`} aria-expanded={expandedIds.has(row.collection.id)} onclick={() => toggleExpanded(row.collection.id)}>{expandedIds.has(row.collection.id) ? '▾' : '▸'}</button>
              {:else}<span class="tree-toggle-placeholder"></span>{/if}
              <button id={`collection-${row.collection.id}`} class:active={selectedCollectionId === row.collection.id} class="nav-item" role="treeitem" aria-level={row.depth + 1} aria-selected={selectedCollectionId === row.collection.id} aria-expanded={row.hasChildren ? expandedIds.has(row.collection.id) : undefined} tabindex={focusedTreeId === row.collection.id || (focusedTreeId === null && index === 0) ? 0 : -1} type="button" onclick={() => oncollection(row.collection)} onfocus={() => focusedTreeId = row.collection.id} onkeydown={(event) => handleCollectionKeydown(event, row)}><Icon name="folder" size={14} /><span class="truncate">{row.collection.name}</span></button>
              <div class="collection-menu-wrap">
                <button class="btn icon ghost collection-action" type="button" aria-label={`Actions for ${row.collection.name}`} aria-expanded={openCollectionMenuId === row.collection.id} aria-controls={`collection-menu-${row.collection.id}`} title="Collection actions" onclick={() => openCollectionMenuId = openCollectionMenuId === row.collection.id ? null : row.collection.id}><span aria-hidden="true">⋯</span></button>
                {#if openCollectionMenuId === row.collection.id}
                  <div id={`collection-menu-${row.collection.id}`} class="collection-menu" role="group" aria-label={`${row.collection.name} actions`}>
                    <button type="button" onclick={() => { openCollectionMenuId = null; onnewcollection(row.collection); }}><Icon name="plus" size={13} /> New subcollection</button>
                    <button class="danger" type="button" title="Deletes subcollections and memberships, but keeps references" onclick={() => { openCollectionMenuId = null; onremovecollection(row.collection); }}><Icon name="trash" size={13} /> Delete collection…</button>
                  </div>
                {/if}
              </div>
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
  .tree-toggle { flex: 0 0 23px; width: 23px; padding: 0; color: var(--ink-muted); }
  .tree-toggle-placeholder { flex: 0 0 23px; }
  .collection-menu-wrap { position: relative; flex: 0 0 auto; }
  .collection-action, .tag-remove { flex: 0 0 auto; opacity: 0; }
  .collection-entry:hover .collection-action, .tag-entry:hover .tag-remove, .collection-action:focus-visible, .tag-remove:focus-visible { opacity: 1; }
  .collection-menu { position: absolute; z-index: 20; top: 100%; right: 0; min-width: 180px; padding: 4px; border: 1px solid var(--rule); border-radius: var(--radius-sm); background: var(--surface); box-shadow: 0 8px 24px rgb(0 0 0 / 16%); }
  .collection-menu button { width: 100%; display: flex; align-items: center; gap: 8px; border: 0; border-radius: var(--radius-sm); background: transparent; padding: 7px 8px; color: var(--ink); text-align: left; font: .75rem var(--font-sans); }
  .collection-menu button:hover, .collection-menu button:focus-visible { background: var(--surface-hover); outline: 0; }
  .collection-menu button.danger { color: var(--danger); }
  .tag-dot { width: 7px; height: 7px; flex: 0 0 auto; border-radius: 50%; background: var(--accent-line); }
  .nav-empty { margin: 4px 7px; color: var(--ink-muted); font: .7rem/1.4 var(--font-sans); }
  .sidebar-foot { display: flex; justify-content: space-between; gap: 8px; padding: 8px 10px; border-top: 1px solid var(--rule); font: .62rem var(--font-sans); }
</style>
