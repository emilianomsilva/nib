<script lang="ts">
  import Icon from '../components/primitives/Icon.svelte';
  import type { HealthResponse, Job } from '../api/types';

  interface Props {
    health: HealthResponse | null;
    backendError: string;
    itemCount: number;
    selectedCount: number;
    jobs: Job[];
    onjobs: () => void;
  }
  let { health, backendError, itemCount, selectedCount, jobs, onjobs }: Props = $props();
  const activeJobs = $derived(jobs.filter((job) => job.status === 'queued' || job.status === 'pending' || job.status === 'running').length);
</script>

<footer class="statusbar">
  <span class="status-item"><span class:ok={health?.status === 'ready' && health.search_index_status !== 'rebuilding'} class:warn={health?.status === 'degraded' || health?.search_index_status === 'rebuilding'} class:bad={!health || health.status === 'not_ready'} class="status-dot"></span>{#if backendError}Backend unavailable{:else if health?.search_index_status === 'rebuilding'}Preparing search index{:else}{health?.status ?? 'Connecting'}{/if}</span>
  <span class="status-spacer"></span>
  <button class="status-item status-button" type="button" onclick={onjobs}><Icon name="activity" size={12} /> {activeJobs ? `${activeJobs} active job${activeJobs === 1 ? '' : 's'}` : 'Background work'} </button>
  <span class="hide-mobile">{itemCount} loaded</span>
  <span class="hide-mobile">{selectedCount} selected</span>
</footer>

<style>
  .status-item { display: inline-flex; align-items: center; gap: 5px; }
  .status-spacer { flex: 1; }
  .status-button { border: 0; background: transparent; color: inherit; padding: 0; font: inherit; }
  .status-button:hover { color: var(--ink); }
  .status-dot { width: 6px; height: 6px; border-radius: 50%; background: var(--ink-muted); }
  .status-dot.ok { background: var(--success); }
  .status-dot.warn { background: var(--warning); }
  .status-dot.bad { background: var(--danger); }
</style>
