<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { CitationEdge, ItemSummary } from '../../api/types';

  interface Props { item: ItemSummary; citations: CitationEdge[] | null; citationItems: Record<number, ItemSummary>; loading: boolean; saving: boolean; error: string; oncreate: (otherId: number, direction: 'citing' | 'cited') => void; ondelete: (citation: CitationEdge) => void; }
  let { item, citations, citationItems, loading, saving, error, oncreate, ondelete }: Props = $props();
  let otherId = $state('');
  let direction = $state<'citing' | 'cited'>('citing');
  function save(): void { const id = Number(otherId); if (id && id !== item.id) { oncreate(id, direction); otherId = ''; } }
</script>

<div class="panel-section"><div class="panel-label">Citation links</div>{#if error}<div class="error-box">{error}</div>{/if}{#if loading && !citations}<div class="loading"><Spinner /> Loading citation links…</div>{:else if citations?.length}{#each citations as citation (citation.id)}<div class="citation-row"><div><strong>{citation.citing_item_id === item.id ? 'Cites' : 'Cited by'}</strong><span>{citationItems[citation.citing_item_id === item.id ? citation.cited_item_id : citation.citing_item_id]?.title ?? `Item ${citation.citing_item_id === item.id ? citation.cited_item_id : citation.citing_item_id}`}</span></div><button class="btn icon ghost danger" type="button" aria-label="Delete citation link" onclick={() => ondelete(citation)}><Icon name="trash" size={13} /></button></div>{/each}{:else}<p class="muted">No citation links for this reference.</p>{/if}</div>
<div class="panel-section"><div class="panel-label">Add citation link</div><div class="field"><label for="citation-other-id">Other item ID</label><input id="citation-other-id" type="number" min="1" bind:value={otherId} /></div><div class="field"><label for="citation-direction">Relationship</label><select id="citation-direction" bind:value={direction}><option value="citing">This item cites the other item</option><option value="cited">The other item cites this item</option></select></div><button class="btn primary" type="button" disabled={saving || !otherId} onclick={save}>{#if saving}<Spinner /> Saving…{:else}<Icon name="link" size={14} /> Add link{/if}</button></div>

<style>
  .panel-section + .panel-section { margin-top: 18px; }
  .citation-row { display: flex; align-items: start; justify-content: space-between; gap: 8px; border-bottom: 1px solid var(--rule-soft); padding: 8px 0; }
  .citation-row div { min-width: 0; display: grid; gap: 3px; }
  .citation-row strong { color: var(--accent); font: 600 .67rem var(--font-sans); }
  .citation-row span { overflow: hidden; color: var(--ink-soft); font-size: .78rem; text-overflow: ellipsis; }
  .loading { display: flex; align-items: center; gap: 8px; color: var(--ink-soft); font: .75rem var(--font-sans); }
</style>
