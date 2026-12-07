<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import type { ImportQueueItem } from '../../state/import.svelte';
  import type { IndexRunResponse } from '../../api/types';

  interface QueueState { items: ImportQueueItem[]; running: boolean; cancelRequested: boolean; }
  interface Props { state: QueueState; indexing: IndexRunResponse | null; onrestore: () => void; oncancel: () => void; onclear: () => void; oncancelindexing: () => void; onclearindexing: () => void; }
  let { state: queue, indexing, onrestore, oncancel, onclear, oncancelindexing, onclearindexing }: Props = $props();
  let expanded = $state(false);
  let indexingExpanded = $state(false);
  const done = $derived(queue.items.filter((item) => item.status === 'complete' || item.status === 'duplicate').length);
  const active = $derived(queue.items.find((item) => item.status === 'uploading'));
  const finished = $derived(!queue.running && queue.items.length > 0);
  const indexingActive = $derived(indexing !== null && isActive(indexing.status));
  const indexingPercent = $derived(indexing && indexing.total_discovered > 0
    ? Math.min(100, (indexing.processed_documents / indexing.total_discovered) * 100)
    : indexingActive ? 4 : 100);

  function isActive(status: IndexRunResponse['status']): boolean {
    return status === 'queued' || status === 'running' || status === 'cancelling';
  }

  function statusLabel(run: IndexRunResponse): string {
    if (run.status === 'completed') return 'Indexing complete';
    if (run.status === 'failed') return 'Indexing failed';
    if (run.status === 'cancelled') return 'Indexing cancelled';
    if (run.status === 'cancelling') return 'Cancelling indexing';
    return 'Indexing documents';
  }

  function phaseLabel(phase: string): string {
    return phase.charAt(0).toUpperCase() + phase.slice(1);
  }
</script>

{#if queue.items.length || indexing}
  <aside class:expanded class="import-tray" aria-label="Background activity">
    {#if indexing}
      <section class="activity-section indexing-section">
        <header class="tray-head">
          <button class="tray-title" type="button" onclick={() => indexingExpanded = !indexingExpanded} aria-expanded={indexingExpanded}>
            <span class:working={indexingActive} class:complete={indexing.status === 'completed'} class:failed={indexing.status === 'failed'} class="tray-dot"></span>
            <strong>{statusLabel(indexing)}</strong>
            <span class="tray-count">{indexing.processed_documents}/{indexing.total_discovered || '…'}</span>
          </button>
          <div class="tray-actions">
            {#if indexingActive}
              <button class="btn icon ghost danger" type="button" aria-label="Cancel indexing" onclick={oncancelindexing}><Icon name="close" size={14} /></button>
            {:else}
              <button class="btn icon ghost" type="button" aria-label="Clear indexing activity" onclick={onclearindexing}><Icon name="trash" size={14} /></button>
            {/if}
          </div>
        </header>
        <div class="tray-progress"><span style={`width:${indexingPercent}%`}></span></div>
        <p class="tray-current">{phaseLabel(indexing.phase)}{#if indexing.current_path} · {indexing.current_path}{/if}</p>
        {#if indexingExpanded}
          <div class="indexing-details">
            <div class="index-stats">
              <span><strong>{indexing.indexed_documents}</strong> indexed</span>
              <span><strong>{indexing.skipped_documents}</strong> skipped</span>
              <span><strong>{indexing.indexed_chunks}</strong> chunks</span>
              <span><strong>{indexing.errors.length}</strong> warnings</span>
            </div>
            <div class="tray-list event-list" role="log" aria-live="polite">
              {#each indexing.events as event}<div class="event-row">{event}</div>{/each}
            </div>
          </div>
        {/if}
      </section>
    {/if}

    {#if queue.items.length}
    <section class="activity-section">
    <header class="tray-head">
      <button class="tray-title" type="button" onclick={() => expanded = !expanded} aria-expanded={expanded}><span class:working={queue.running} class="tray-dot"></span><strong>{queue.running ? 'Importing documents' : 'Import complete'}</strong><span class="tray-count">{done}/{queue.items.length}</span></button>
      <div class="tray-actions"><button class="btn icon ghost" type="button" aria-label="Restore import dialog" onclick={onrestore}><Icon name="upload" size={14} /></button>{#if queue.running}<button class="btn icon ghost danger" type="button" aria-label="Cancel import" onclick={oncancel}><Icon name="close" size={14} /></button>{:else}<button class="btn icon ghost" type="button" aria-label="Clear import queue" onclick={onclear}><Icon name="trash" size={14} /></button>{/if}</div>
    </header>
    {#if active}<div class="tray-progress"><span style={`width:${Math.max(4, (done / queue.items.length) * 100)}%`}></span></div><p class="tray-current">Sending {active.name}</p>{/if}
    {#if queue.cancelRequested && queue.running}<p class="tray-current">Cancelling after the current request…</p>{/if}
    {#if expanded}
      <div class="tray-list">{#each queue.items as item (item.id)}<div class="tray-row"><span class:status-error={item.status === 'error'} class:status-done={item.status === 'complete' || item.status === 'duplicate'} class:status-cancelled={item.status === 'cancelled'} class="status-mark" aria-hidden="true"></span><div class="tray-file"><strong>{item.name}</strong><small>{item.status}{item.status === 'duplicate' && item.result ? ` · matches “${item.result.title || 'existing reference'}” (#${item.result.item_id}) · SHA-256 ${item.result.sha256}` : ''}{item.message ? ` · ${item.message}` : ''}</small></div></div>{/each}</div>
    {/if}
    {#if finished && !expanded}<button class="tray-summary" type="button" onclick={() => expanded = true}>Review per-file results</button>{/if}
    </section>
    {/if}
  </aside>
{/if}

<style>
  .import-tray { position: fixed; z-index: 180; right: 14px; bottom: 42px; width: min(460px, calc(100vw - 28px)); max-height: min(620px, calc(100vh - 70px)); overflow: auto; border: 1px solid var(--rule); border-radius: var(--radius-md); background: var(--surface-raised); box-shadow: var(--shadow-float); font-family: var(--font-sans); }
  .activity-section + .activity-section { border-top: 1px solid var(--rule); }
  .tray-head { display: flex; align-items: center; gap: 8px; padding: 8px 9px; }
  .tray-title { min-width: 0; flex: 1; display: flex; align-items: center; gap: 7px; overflow: hidden; border: 0; background: transparent; padding: 0; text-align: left; }
  .tray-title strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: .74rem; }
  .tray-count { color: var(--ink-muted); font: .65rem var(--font-mono); }
  .tray-dot, .status-mark { width: 7px; height: 7px; flex: 0 0 auto; border-radius: 50%; background: var(--ink-muted); }
  .tray-dot.working { background: var(--accent); animation: pulse 1.1s infinite ease-in-out; }
  .tray-dot.complete { background: var(--success); }
  .tray-dot.failed { background: var(--danger); }
  .tray-actions { display: flex; gap: 2px; }
  .tray-actions .btn { width: 26px; min-height: 26px; }
  .tray-progress { height: 2px; background: var(--bg-subtle); }
  .tray-progress span { display: block; height: 100%; background: var(--accent); transition: width .2s ease; }
  .tray-current, .tray-summary { margin: 0; padding: 6px 10px 8px; color: var(--ink-muted); font-size: .67rem; }
  .tray-summary { width: 100%; border: 0; border-top: 1px solid var(--rule-soft); background: transparent; text-align: left; color: var(--accent); cursor: pointer; }
  .tray-list { max-height: 250px; overflow: auto; border-top: 1px solid var(--rule-soft); padding: 3px 9px 7px; }
  .indexing-details { border-top: 1px solid var(--rule-soft); }
  .index-stats { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 5px; padding: 8px 10px; color: var(--ink-muted); font-size: .62rem; }
  .index-stats span { display: grid; gap: 2px; }
  .index-stats strong { color: var(--ink); font: 600 .75rem var(--font-mono); }
  .event-list { max-height: 230px; }
  .event-row { border-bottom: 1px solid var(--rule-soft); padding: 5px 0; color: var(--ink-muted); font: .62rem/1.35 var(--font-mono); overflow-wrap: anywhere; }
  .event-row:last-child { border-bottom: 0; }
  .tray-row { display: flex; align-items: start; gap: 7px; padding: 6px 0; border-bottom: 1px solid var(--rule-soft); }
  .tray-row:last-child { border-bottom: 0; }
  .tray-file { min-width: 0; display: grid; gap: 2px; }
  .tray-file strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: .69rem; font-weight: 600; }
  .tray-file small { overflow-wrap: anywhere; color: var(--ink-muted); font-size: .62rem; }
  .status-mark.status-done { background: var(--success); }
  .status-mark.status-error { background: var(--danger); }
  .status-mark.status-cancelled { background: var(--warning); }
  @keyframes pulse { 50% { opacity: .4; } }
  @media (max-width: 660px) { .import-tray { right: 8px; bottom: calc(var(--status-h) + 8px); width: calc(100vw - 16px); } .index-stats { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
