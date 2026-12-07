<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { EnrichAllStats, EnrichmentPreviewResponse, EnrichmentProvidersResponse, EnrichmentReport, ItemSummary } from '../../api/types';
  import { displayValue, formatDate } from '../../lib/formatting';
  import { selectableEnrichmentFields } from './diff';

  interface Props { item: ItemSummary; providers: EnrichmentProvidersResponse | null; preview: EnrichmentPreviewResponse | null; history: EnrichmentReport[] | null; loading: boolean; applying: boolean; error: string; onpreview: (provider: string) => void; onapply: (fields: string[], runId: number) => void; onhistory: () => void; onenrichall: () => Promise<EnrichAllStats | void> | void; }
  let { item, providers, preview, history, loading, applying, error, onpreview, onapply, onhistory, onenrichall }: Props = $props();
  let provider = $state('auto');
  let selectedFields = $state<string[]>([]);
  let enrichAllState = $state<{ running: boolean; stats: EnrichAllStats | null; message: string }>({ running: false, stats: null, message: '' });

  async function runEnrichAll(): Promise<void> {
    if (enrichAllState.running) return;
    enrichAllState.running = true;
    enrichAllState.message = '';
    try {
      const stats = await onenrichall();
      if (stats) enrichAllState.stats = stats;
      enrichAllState.message = '';
    } finally {
      enrichAllState.running = false;
    }
  }

  $effect(() => {
    if (preview?.report) selectedFields = selectableEnrichmentFields(preview.report.fields);
  });

  const changes = $derived(preview?.report?.fields ?? []);
  const safeCount = $derived(selectableEnrichmentFields(changes).length);

  function toggle(field: string, checked: boolean): void { selectedFields = checked ? [...selectedFields, field] : selectedFields.filter((entry) => entry !== field); }
  function selectSafe(): void { selectedFields = selectableEnrichmentFields(changes); }
  function apply(): void { if (preview?.report && selectedFields.length) onapply(selectedFields, preview.report.run_id); }
</script>

<div class="panel-section"><div class="panel-label">Metadata enrichment</div><div class="enrich-summary"><strong>{providers?.canonical_provider ? `${providers.canonical_provider} is canonical` : 'OpenAlex is canonical'}</strong><span>Automatic enrichment is preview-only until you select fields. Alternative providers are explicit manual previews.</span></div>{#if error}<div class="error-box">{error}</div>{/if}<div class="field"><label for="enrichment-provider">Provider</label><select id="enrichment-provider" bind:value={provider}><option value="auto">Automatic · OpenAlex first</option>{#each (providers?.providers ?? []) as available}{#if available !== providers?.canonical_provider}<option value={available}>{available}</option>{/if}{/each}</select></div><div class="panel-actions"><button class="btn primary" type="button" disabled={loading} onclick={() => onpreview(provider)}>{#if loading}<Spinner /> Previewing…{:else}<Icon name="spark" size={14} /> Preview changes{/if}</button><button class="btn" type="button" onclick={onhistory}>History</button></div></div>

<div class="panel-section"><div class="panel-label">Enrich entire library</div><p class="muted">Runs the canonical provider cascade over every item in the library. Long-running; progress appears below.</p><div class="panel-actions"><button class="btn secondary" type="button" disabled={enrichAllState.running} onclick={() => void runEnrichAll()}>{#if enrichAllState.running}<Spinner /> Enriching…{:else}<Icon name="spark" size={14} /> Enrich all{/if}</button></div>{#if enrichAllState.stats}<div class="enrich-all-stats"><span class="tag">Total {enrichAllState.stats.total_items}</span><span class="tag success">Enriched {enrichAllState.stats.enriched_items}</span><span class="tag">Unchanged {enrichAllState.stats.unchanged_items}</span><span class="tag danger">Failed {enrichAllState.stats.failed_items}</span></div>{/if}</div>

{#if preview?.report}<div class="panel-section"><div class="diff-toolbar"><div><div class="panel-label">Field comparison</div><span class="muted">{preview.report.providers_queried.join(', ') || preview.report.requested_provider} · run #{preview.report.run_id}</span></div><button class="btn" type="button" onclick={selectSafe} disabled={!safeCount}>Select all safe changes</button></div>{#if preview.warnings.length}<div class="notice-box">{preview.warnings.join(' · ')}</div>{/if}<div class="diff-list">{#each changes as change (change.field)}<label class:locked={change.locked} class="diff-row"><input type="checkbox" checked={selectedFields.includes(change.field)} disabled={change.locked || change.action === 'unchanged' || change.candidate === undefined} onchange={(event) => toggle(change.field, (event.currentTarget as HTMLInputElement).checked)} /><span class="diff-field">{change.field}</span><span class="diff-values"><span class="diff-status">{change.action}{change.source ? ` · ${change.source}` : ''}</span><span class="diff-before">Current: {displayValue(change.before)}</span><span class="diff-after">Proposed: {displayValue(change.candidate)}</span></span></label>{/each}</div><div class="panel-actions"><button class="btn primary" type="button" disabled={applying || !selectedFields.length} onclick={apply}>{#if applying}<Spinner /> Applying…{:else}<Icon name="check" size={14} /> Apply {selectedFields.length || ''} selected{/if}</button><span class="muted">Reference version {item.version}</span></div></div>{/if}

<div class="notice-box provenance-note"><Icon name="info" size={14} /> Provenance and locked/manual field status come from the backend enrichment report. Nib does not merge provider data in the browser.</div>

{#if history}
  <div class="panel-section history-section"><div class="panel-label">Enrichment history</div>{#if history.length}{#each history as report (report.run_id)}<details class="history-row"><summary><span>Run #{report.run_id} · {report.requested_provider || report.canonical_provider}</span><small>{report.mode} · {formatDate(report.created_at)}</small></summary><div class="history-fields">{#each report.fields as field (field.field)}<span class="tag">{field.field}: {field.action}</span>{/each}{#if report.warnings.length}<p class="muted">{report.warnings.join(' · ')}</p>{/if}</div></details>{/each}{:else}<p class="muted">No enrichment runs have been recorded for this reference.</p>{/if}</div>
{/if}

<style>
  .panel-section + .panel-section { margin-top: 18px; }
  .enrich-all-stats { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 9px; }
  .enrich-all-stats .tag.success { color: var(--success); }
  .enrich-all-stats .tag.danger { color: var(--danger); }
  .enrich-summary { display: grid; gap: 3px; border: 1px solid var(--accent-line); border-radius: var(--radius-sm); background: var(--accent-soft); padding: 10px; }
  .enrich-summary strong { font-size: .83rem; }
  .enrich-summary span { color: var(--ink-soft); font-size: .74rem; }
  .diff-toolbar { display: flex; align-items: start; justify-content: space-between; gap: 8px; }
  .diff-toolbar > div { min-width: 0; }
  .diff-toolbar .muted { font: .66rem var(--font-mono); }
  .diff-list { border-top: 1px solid var(--rule); }
  .diff-row { display: grid; grid-template-columns: 22px 75px minmax(0, 1fr); gap: 7px; align-items: start; padding: 8px 0; border-bottom: 1px solid var(--rule-soft); }
  .diff-row.locked { opacity: .68; }
  .diff-field { overflow-wrap: anywhere; color: var(--ink-muted); font: 600 .65rem var(--font-sans); }
  .diff-values { min-width: 0; display: grid; gap: 2px; }
  .diff-status { color: var(--accent); font: .63rem var(--font-mono); }
  .diff-before, .diff-after { overflow-wrap: anywhere; font-size: .73rem; }
  .diff-before { color: var(--ink-muted); }
  .diff-after { color: var(--ink); }
  .provenance-note { display: flex; align-items: start; gap: 7px; margin-top: 18px; }
  .history-row { border-bottom: 1px solid var(--rule-soft); padding: 7px 0; }
  .history-row summary { display: flex; justify-content: space-between; gap: 8px; cursor: pointer; color: var(--ink-soft); font-size: .74rem; }
  .history-row summary small { color: var(--ink-muted); font: .62rem var(--font-mono); }
  .history-fields { display: flex; flex-wrap: wrap; gap: 5px; padding: 8px 0 2px; }
  .history-fields p { width: 100%; margin: 2px 0 0; font: .68rem var(--font-sans); }
</style>
