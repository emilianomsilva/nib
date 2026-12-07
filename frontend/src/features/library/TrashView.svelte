<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { ItemSummary } from '../../api/types';
  import { authorsLabel, formatDate } from '../../lib/formatting';

  interface Props {
    items: ItemSummary[];
    loading: boolean;
    error: string;
    onrefresh: () => void;
    onrestore: (item: ItemSummary) => void;
    ondelete: (item: ItemSummary) => void;
    onempty: () => void;
  }

  let { items, loading, error, onrefresh, onrestore, ondelete, onempty }: Props = $props();
</script>

<section class="trash-view" aria-label="Trash">
  <header class="trash-heading">
    <div><h1>Trash</h1><p>References stay here until you restore or permanently delete them.</p></div>
    <div class="heading-actions"><button class="btn" type="button" disabled={loading} onclick={onrefresh}><Icon name="refresh" size={14} /> Refresh</button><button class="btn danger" type="button" disabled={loading || !items.length} onclick={onempty}>Empty Trash…</button></div>
  </header>
  {#if error}<div class="error-box">{error}</div>{/if}
  {#if loading && !items.length}
    <div class="empty"><Spinner /> Loading Trash…</div>
  {:else if !items.length}
    <div class="empty"><Icon name="trash" size={20} /><strong>Trash is empty</strong><span>References you move here can be restored later.</span></div>
  {:else}
    <div class="trash-list">
      {#each items as item (item.id)}
        <article class="trash-item">
          <div class="item-copy"><strong>{item.title}</strong><span>{authorsLabel(item.authors)}{item.year ? ` · ${item.year}` : ''}</span><small>Moved to Trash {formatDate(item.updated_at)}</small></div>
          <div class="item-actions"><button class="btn" type="button" onclick={() => onrestore(item)}>Restore</button><button class="btn danger" type="button" onclick={() => ondelete(item)}>Delete permanently…</button></div>
        </article>
      {/each}
    </div>
  {/if}
</section>

<style>
  .trash-view { height: 100%; overflow: auto; padding: 20px 24px; }
  .trash-heading { display: flex; align-items: start; justify-content: space-between; gap: 16px; margin-bottom: 16px; }
  h1 { margin: 0; color: var(--ink); font: 600 1.1rem var(--font-sans); }
  .trash-heading p { margin: 5px 0 0; color: var(--ink-muted); font: .76rem var(--font-sans); }
  .heading-actions { display: flex; flex-wrap: wrap; gap: 6px; }
  .trash-list { display: grid; gap: 7px; }
  .trash-item { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 10px 12px; border: 1px solid var(--rule); border-radius: var(--radius-sm); background: var(--surface); }
  .item-copy { min-width: 0; display: grid; gap: 4px; }
  .item-copy strong { overflow: hidden; color: var(--ink); text-overflow: ellipsis; white-space: nowrap; font: 600 .82rem var(--font-sans); }
  .item-copy span, .item-copy small { color: var(--ink-muted); font: .68rem var(--font-sans); }
  .item-actions { display: flex; flex: 0 0 auto; gap: 6px; }
  .empty { min-height: 180px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 9px; color: var(--ink-muted); font: .76rem var(--font-sans); }
  @media (max-width: 760px) { .trash-item { align-items: stretch; flex-direction: column; } .item-actions { flex-wrap: wrap; } }
</style>
