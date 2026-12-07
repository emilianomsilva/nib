<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { Attachment, ChunkPage } from '../../api/types';
  import { formatBytes } from '../../lib/formatting';

  interface Props {
    attachments: Attachment[] | null;
    chunks: ChunkPage | null;
    loading: boolean;
    uploading: boolean;
    error: string;
    onupload: (file: File) => void;
    onopen: (attachment: Attachment) => void;
    ondelete: (attachment: Attachment) => void;
    onmorechunks: () => void;
  }
  let { attachments, chunks, loading, uploading, error, onupload, onopen, ondelete, onmorechunks }: Props = $props();

  function selectFile(event: Event): void {
    const file = (event.currentTarget as HTMLInputElement).files?.[0];
    if (file) onupload(file);
    (event.currentTarget as HTMLInputElement).value = '';
  }
</script>

<div class="panel-section">
  <div class="panel-label">Files</div>
  {#if error}<div class="error-box">{error}</div>{/if}
  {#if loading && !attachments}<div class="loading"><Spinner /> Loading attachment inventory…</div>{:else if attachments?.length}
    {#each attachments as attachment (attachment.id)}
      <div class="attachment-row">
        <div class="attachment-icon"><Icon name="file" size={17} /></div>
        <div class="truncate">
          <strong class="attachment-title">{attachment.path.split(/[\\/]/).pop() || 'Attachment'}</strong>
          <div class="attachment-meta">{attachment.mime_type || 'file'} · {formatBytes(attachment.size)} · backend-managed</div>
        </div>
        <button class="btn icon" type="button" aria-label="Open in default application" title="Open in default application (Okular / Evince / Adobe)" onclick={() => onopen(attachment)}>
          <Icon name="external" size={14} />
        </button>
        <button class="btn icon ghost danger" type="button" aria-label="Delete attachment" title="Delete attachment" onclick={() => ondelete(attachment)}>
          <Icon name="trash" size={14} />
        </button>
      </div>
    {/each}
  {:else}<p class="muted">No attachments have been added.</p>{/if}
  <label class="upload-button btn" class:busy={uploading}><Icon name="upload" size={14} /> {#if uploading}Uploading and extracting…{:else}Upload document{/if}<input type="file" accept="application/pdf,.pdf,.txt,.html,.htm,.docx,.md" disabled={uploading} onchange={selectFile} /></label>
</div>

<div class="panel-section">
  <div class="panel-label">Extracted text</div>
  {#if !chunks && loading}<div class="loading"><Spinner /> Loading the first bounded chunk page…</div>{:else if chunks?.chunks.length}
    {#each chunks.chunks as chunk (chunk.id)}<article class="chunk"><div class="chunk-head"><span>{chunk.section || chunk.kind || 'Document text'}</span><span class="mono">{chunk.page_start ? `p. ${chunk.page_start}` : chunk.source_locator || 'locator unavailable'}</span></div><p>{chunk.text}</p></article>{/each}
    {#if chunks.has_more}<button class="btn" type="button" onclick={onmorechunks}>Load more extracted text</button>{/if}
  {:else}<div class="notice-box">No extracted text is available yet. Processing may still be queued.</div>{/if}
</div>

<style>
  .panel-section { display: flex; flex-direction: column; gap: 8px; margin-bottom: 16px; }
  .panel-label { font: 700 .68rem var(--font-mono); text-transform: uppercase; letter-spacing: .08em; color: var(--accent); }
  .attachment-row { display: flex; align-items: center; gap: 8px; padding: 6px 8px; border: 1px solid var(--rule); border-radius: var(--radius-sm); background: var(--surface); }
  .attachment-icon { color: var(--accent); display: flex; }
  .attachment-title { display: block; font: 600 .74rem var(--font-sans); color: var(--ink); }
  .attachment-meta { font: .64rem var(--font-mono); color: var(--ink-muted); }
  .truncate { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .upload-button { cursor: pointer; align-self: flex-start; }
  .upload-button input { display: none; }
  .chunk { padding: 8px; border: 1px solid var(--rule-soft); border-radius: var(--radius-sm); background: var(--surface); margin-bottom: 6px; }
  .chunk-head { display: flex; justify-content: space-between; font: 600 .68rem var(--font-sans); color: var(--ink-muted); margin-bottom: 4px; }
  .chunk p { margin: 0; font: .74rem/1.45 var(--font-sans); color: var(--ink); white-space: pre-wrap; word-break: break-word; }
  .loading, .muted { font: .74rem var(--font-sans); color: var(--ink-muted); }
  .error-box { padding: 6px 8px; background: var(--danger-soft); color: var(--danger); border-radius: var(--radius-sm); font-size: .74rem; }
  .notice-box { padding: 6px 8px; background: var(--bg-subtle); color: var(--ink-muted); border-radius: var(--radius-sm); font-size: .74rem; }
</style>
