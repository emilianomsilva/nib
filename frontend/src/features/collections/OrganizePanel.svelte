<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { Collection, ItemSummary, Tag } from '../../api/types';

  interface Props { item: ItemSummary; collections: Collection[]; tags: Tag[]; itemCollections: Collection[] | null; loading: boolean; error: string; onaddcollection: (id: number) => void; onremovecollection: (id: number) => void; onaddtag: (id: number) => void; onremovetag: (id: number) => void; onnewcollection: () => void; onnewtag: () => void; }
  let { item, collections, tags, itemCollections, loading, error, onaddcollection, onremovecollection, onaddtag, onremovetag, onnewcollection, onnewtag }: Props = $props();
  let collectionChoice = $state('');
  let tagChoice = $state('');
  const assignedCollectionIds = $derived(new Set((itemCollections ?? []).map((collection) => collection.id)));

  function addCollection(): void { const id = Number(collectionChoice); if (id) { onaddcollection(id); collectionChoice = ''; } }
  function addTag(): void { const id = Number(tagChoice); if (id) { onaddtag(id); tagChoice = ''; } }
</script>

<div class="panel-section"><div class="panel-label">Collections</div>{#if error}<div class="error-box">{error}</div>{/if}{#if loading && !itemCollections}<div class="loading"><Spinner /> Loading membership…</div>{:else if itemCollections?.length}{#each itemCollections as collection (collection.id)}<div class="membership"><span class="tag"><Icon name="folder" size={12} /> {collection.name}</span><button class="btn icon ghost danger" type="button" aria-label={`Remove from ${collection.name}`} title="Remove collection membership; keep the reference in your library" onclick={() => onremovecollection(collection.id)}><Icon name="close" size={13} /></button></div>{/each}{:else}<p class="muted">Not in a collection.</p>{/if}<div class="field-row compact-fields"><select aria-label="Add to collection" bind:value={collectionChoice}><option value="">Add to collection…</option>{#each collections.filter((collection) => !assignedCollectionIds.has(collection.id)) as collection (collection.id)}<option value={collection.id}>{collection.name}</option>{/each}</select><button class="btn" type="button" disabled={!collectionChoice} onclick={addCollection}>Add</button></div><button class="btn ghost" type="button" onclick={onnewcollection}><Icon name="plus" size={13} /> New collection</button></div>
<div class="panel-section"><div class="panel-label">Tags</div><div class="tag-list">{#if item.tags.length}{#each item.tags as tag}<span class="tag">{tag}</span>{/each}{:else}<span class="muted">No tags assigned.</span>{/if}</div><div class="field-row compact-fields"><select aria-label="Add tag" bind:value={tagChoice}><option value="">Add tag…</option>{#each tags.filter((tag) => !item.tags.includes(tag.name)) as tag (tag.id)}<option value={tag.id}>{tag.name}</option>{/each}</select><button class="btn" type="button" disabled={!tagChoice} onclick={addTag}>Add</button></div><div class="panel-actions"><button class="btn ghost" type="button" onclick={onnewtag}><Icon name="plus" size={13} /> New tag</button></div><p class="muted organize-hint">Tag membership is authoritative in the backend; this panel refreshes the selected item after each change.</p></div>

<style>
  .panel-section + .panel-section { margin-top: 18px; }
  .membership { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 5px 0; border-bottom: 1px solid var(--rule-soft); }
  .field-row.compact-fields { grid-template-columns: minmax(0, 1fr) auto; margin-top: 10px; }
  .field-row select { min-width: 0; border: 1px solid var(--rule); border-radius: var(--radius-sm); background: var(--surface); padding: 6px; font: .74rem var(--font-sans); }
  .tag-list { display: flex; flex-wrap: wrap; gap: 5px; }
  .loading { display: flex; align-items: center; gap: 8px; color: var(--ink-soft); font: .75rem var(--font-sans); }
  .organize-hint { margin-top: 10px; font: .7rem/1.4 var(--font-sans); }
</style>
