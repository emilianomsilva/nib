<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import Modal from '../../components/primitives/Modal.svelte';
  import type { Collection } from '../../api/types';
  import type { ImportQueueItem } from '../../state/import.svelte';

  type ImportFormat = 'bibtex' | 'ris' | 'csljson' | 'document';
  type CollectionMode = 'none' | 'existing' | 'new';
  interface QueueState { items: ImportQueueItem[]; running: boolean; cancelRequested: boolean; }
  interface Props {
    format?: ImportFormat;
    text: string;
    files: File[];
    result: { imported?: number; errors?: string[]; title?: string } | null;
    queue: QueueState;
    maxUploadBytes: number;
    collections: Collection[];
    collectionMode: CollectionMode;
    collectionId: number | null;
    newCollectionName: string;
    modalError: string;
    onformat?: (format: ImportFormat) => void;
    ontext: (value: string) => void;
    onfiles: (files: FileList | File[]) => void;
    oncollectionmode: (mode: CollectionMode) => void;
    oncollectionid: (id: number | null) => void;
    onnewcollectionname: (value: string) => void;
    onstart: () => void;
    oncancel: () => void;
    onclearqueue: () => void;
    onminimize: () => void;
    onclose: () => void;
  }

  let { text, files, result, queue, maxUploadBytes, collections, collectionMode, collectionId, newCollectionName, modalError, ontext, onfiles, oncollectionmode, oncollectionid, onnewcollectionname, onstart, oncancel, onclearqueue, onminimize, onclose }: Props = $props();
  
  const allSupportedExtensions = '.pdf,.epub,.txt,.text,.html,.htm,.docx,.doc,.md,.markdown,.tex,.latex,.bib,.bibtex,.ris,.json,.csljson';
  const active = $derived(queue.running);
  let showPasteText = $state(false);

  function base64ToFile(picked: { name: string; content_base64: string; size: number }): File {
    const binaryString = atob(picked.content_base64);
    const bytes = new Uint8Array(binaryString.length);
    for (let i = 0; i < binaryString.length; i++) {
      bytes[i] = binaryString.charCodeAt(i);
    }
    return new File([bytes], picked.name);
  }

  async function handlePickFolder(event: MouseEvent): Promise<void> {
    const isTauri = typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);
    if (isTauri) {
      event.preventDefault();
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const pickedFiles = await invoke<Array<{ name: string; content_base64: string; size: number }>>('pick_folder_files');
        if (pickedFiles && pickedFiles.length > 0) {
          const loaded = pickedFiles.map(base64ToFile);
          onfiles(loaded);
          return;
        }
      } catch (err) {
        console.warn('Tauri folder picker error, falling back to input:', err);
      }
    }
    document.getElementById('import-folder')?.click();
  }

  async function handlePickFiles(event: MouseEvent): Promise<void> {
    const isTauri = typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);
    if (isTauri) {
      event.preventDefault();
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const pickedFiles = await invoke<Array<{ name: string; content_base64: string; size: number }>>('pick_files');
        if (pickedFiles && pickedFiles.length > 0) {
          const loaded = pickedFiles.map(base64ToFile);
          onfiles(loaded);
          return;
        }
      } catch (err) {
        console.warn('Tauri files picker error, falling back to input:', err);
      }
    }
    document.getElementById('import-file')?.click();
  }

  function displayResult(item: ImportQueueItem): string {
    if (item.status === 'complete') return `${item.result?.title || item.message || 'Complete'}${item.chunkStatus && item.chunkStatus !== 'ready' ? ` · chunking ${item.chunkStatus}` : ''}`;
    if (item.status === 'duplicate') return 'Duplicate detected';
    return item.message || item.status;
  }

  function formatBytes(bytes: number): string {
    if (bytes % (1024 * 1024) === 0) return `${bytes / (1024 * 1024)} MiB`;
    return `${Math.round(bytes / 1024)} KiB`;
  }
</script>

<Modal title="Import documents & references" wide={true} open={true} onclose={onclose}>
  <div class="drop-zone" role="region" aria-label="Drop import files or folders"
       ondragover={(event) => event.preventDefault()}
       ondrop={(event) => {
         event.preventDefault();
         if (event.dataTransfer?.files.length) onfiles(event.dataTransfer.files);
       }}>
    <div class="drop-icon"><Icon name="upload" size={28} /></div>
    <div class="drop-title">Select or drop any files or folder here</div>
    <p class="drop-subtitle">Auto-detects PDF, EPUB, DOCX, Markdown, Text, HTML, BibTeX (.bib), RIS, and CSL-JSON.</p>
    <div class="picker-row">
      <button class="pick-button primary" type="button" onclick={handlePickFiles}>
        <Icon name="file" size={15} /> Select Files
      </button>
      <input id="import-file" type="file" multiple accept={allSupportedExtensions} style="display:none" onchange={(event) => onfiles((event.currentTarget as HTMLInputElement).files ?? [])} />
      <button class="pick-button secondary" type="button" onclick={handlePickFolder}>
        <Icon name="folder" size={15} /> Select Folder
      </button>
      <input id="import-folder" type="file" multiple webkitdirectory style="display:none" onchange={(event) => onfiles((event.currentTarget as HTMLInputElement).files ?? [])} />
    </div>
    <small class="field-help">Folders are scanned recursively. The maximum file size is {formatBytes(maxUploadBytes)} per file.</small>
  </div>

  {#if files.length}
    <div class="selection-box">
      <div class="selection-header">
        <strong>{files.length} file{files.length === 1 ? '' : 's'} queued for import</strong>
        <button class="btn-link" type="button" onclick={() => onfiles([])}>Clear selection</button>
      </div>
      <div class="selection-list">
        {#each files.slice(0, 8) as file}
          <div class="selection-item"><Icon name="file" size={12} /> {(file as File & { webkitRelativePath?: string }).webkitRelativePath || file.name}</div>
        {/each}
        {#if files.length > 8}
          <div class="selection-more">+ {files.length - 8} more files...</div>
        {/if}
      </div>
    </div>
  {/if}

  <section class="import-section">
    <div class="section-heading">
      <div>
        <div class="panel-label">Collection assignment</div>
        <p class="soft">Optionally assign imported items to a collection.</p>
      </div>
    </div>
    <div class="collection-choice" role="radiogroup" aria-label="Import collection assignment">
      <label><input type="radio" name="import-collection-mode" checked={collectionMode === 'none'} onchange={() => oncollectionmode('none')} /> None</label>
      <label><input type="radio" name="import-collection-mode" checked={collectionMode === 'existing'} onchange={() => oncollectionmode('existing')} /> Existing</label>
      <label><input type="radio" name="import-collection-mode" checked={collectionMode === 'new'} onchange={() => oncollectionmode('new')} /> New</label>
    </div>
    {#if collectionMode === 'existing'}
      <div class="field">
        <label for="import-collection">Collection</label>
        <select id="import-collection" value={collectionId ?? ''} onchange={(event) => { const value = (event.currentTarget as HTMLSelectElement).value; oncollectionid(value ? Number(value) : null); }}>
          <option value="">Choose a collection…</option>
          {#each collections as collection (collection.id)}
            <option value={collection.id}>{collection.name}</option>
          {/each}
        </select>
      </div>
    {:else if collectionMode === 'new'}
      <div class="field">
        <label for="import-new-collection">New collection name</label>
        <input id="import-new-collection" value={newCollectionName} placeholder="e.g. 2026 reading" oninput={(event) => onnewcollectionname((event.currentTarget as HTMLInputElement).value)} />
      </div>
    {/if}
  </section>

  <div class="paste-toggle">
    <button class="btn-link" type="button" onclick={() => showPasteText = !showPasteText}>
      {showPasteText ? '▲ Hide raw bibliography text' : '▼ Or paste raw BibTeX / RIS / CSL-JSON text'}
    </button>
  </div>

  {#if showPasteText}
    <div class="field">
      <label for="import-content">Bibliography text content</label>
      <textarea id="import-content" rows="6" value={text} oninput={(event) => ontext((event.currentTarget as HTMLTextAreaElement).value)} placeholder="Paste BibTeX, RIS, or CSL-JSON here."></textarea>
    </div>
  {/if}

  {#if queue.items.length}
    <section class="queue-results">
      <div class="panel-label">Progress & Results</div>
      {#each queue.items as item (item.id)}
        <div class="queue-row">
          <span class:ok={item.status === 'complete' || item.status === 'duplicate'} class:error={item.status === 'error'} class:cancelled={item.status === 'cancelled'} class="queue-status">
            {item.status === 'uploading' ? '…' : item.status === 'complete' ? 'OK' : item.status === 'duplicate' ? 'DUP' : item.status === 'error' ? 'ERR' : item.status === 'cancelled' ? 'STOP' : 'WAIT'}
          </span>
          <div>
            <strong>{item.name}</strong>
            <small>{displayResult(item)}</small>
          </div>
        </div>
      {/each}
    </section>
  {/if}

  {#if result}
    <div class="notice-box result-box">
      {#if result.title}Ingested: {result.title}{:else}Imported {result.imported ?? 0} record{result.imported === 1 ? '' : 's'}.{/if}
      {#if result.errors?.length}
        <ul>
          {#each result.errors as issue}
            <li>{issue}</li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}

  {#if modalError}
    <div class="error-box">{modalError}</div>
  {/if}

  {#snippet footer()}
    {#if active}
      <button class="btn" type="button" onclick={onminimize}>Minimize</button>
      <button class="btn danger" type="button" onclick={oncancel}>Cancel queue</button>
    {:else}
      <button class="btn" type="button" onclick={onclose}>Close</button>
      {#if queue.items.length}
        <button class="btn" type="button" onclick={onclearqueue}>Clear results</button>
      {/if}
    {/if}
    <button class="btn primary" type="button" disabled={active || (!files.length && !text.trim())} onclick={onstart}>
      {#if active}<Spinner /> Processing…{:else}<Icon name="upload" size={14} /> Start import{/if}
    </button>
  {/snippet}
</Modal>

<style>
  .drop-zone {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    border: 2px dashed var(--rule);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    padding: 20px 16px;
    text-align: center;
    margin-bottom: 12px;
    transition: border-color 0.15s ease, background 0.15s ease;
  }
  .drop-zone:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .drop-icon {
    color: var(--accent);
    margin-bottom: 6px;
  }
  .drop-title {
    font: 600 0.95rem var(--font-sans);
    color: var(--ink);
    margin-bottom: 4px;
  }
  .drop-subtitle {
    font: 0.72rem/1.4 var(--font-sans);
    color: var(--ink-muted);
    max-width: 480px;
    margin: 0 0 12px 0;
  }
  .picker-row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    justify-content: center;
    margin-bottom: 6px;
  }
  .pick-button {
    min-height: 36px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border-radius: var(--radius-sm);
    padding: 8px 16px;
    cursor: pointer;
    font: 600 0.8rem var(--font-sans);
    transition: all 0.15s ease;
  }
  .pick-button.primary {
    background: var(--accent);
    color: white;
    border: 1px solid var(--accent);
  }
  .pick-button.primary:hover {
    filter: brightness(1.08);
  }
  .pick-button.secondary {
    background: var(--bg);
    border: 1px solid var(--rule);
    color: var(--ink);
  }
  .pick-button.secondary:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .field-help {
    display: block;
    margin-top: 4px;
    color: var(--ink-muted);
    font: 0.68rem var(--font-sans);
  }
  .selection-box {
    background: var(--bg-subtle);
    border: 1px solid var(--rule-soft);
    border-radius: var(--radius-sm);
    padding: 10px;
    margin-bottom: 12px;
  }
  .selection-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
    font-size: 0.76rem;
  }
  .selection-list {
    display: grid;
    gap: 4px;
    max-height: 140px;
    overflow-y: auto;
  }
  .selection-item {
    display: flex;
    align-items: center;
    gap: 6px;
    font: 0.7rem var(--font-mono);
    color: var(--ink-soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .selection-more {
    font: italic 0.68rem var(--font-sans);
    color: var(--ink-muted);
    padding-top: 2px;
  }
  .btn-link {
    background: none;
    border: none;
    color: var(--accent);
    cursor: pointer;
    font: 600 0.72rem var(--font-sans);
    padding: 0;
  }
  .btn-link:hover {
    text-decoration: underline;
  }
  .paste-toggle {
    margin: 8px 0 10px;
  }
  .import-section {
    display: grid;
    gap: 8px;
    margin: 8px 0 12px;
    border: 1px solid var(--rule-soft);
    border-radius: var(--radius-sm);
    padding: 10px;
  }
  .section-heading p {
    margin: 0;
    font-size: 0.72rem;
  }
  .collection-choice {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    color: var(--ink-soft);
    font: 0.75rem var(--font-sans);
  }
  .import-section .field {
    margin: 0;
  }
  .queue-results {
    margin-top: 12px;
    border-top: 1px solid var(--rule);
    padding-top: 10px;
    max-height: 200px;
    overflow-y: auto;
  }
  .queue-row {
    display: grid;
    grid-template-columns: 42px minmax(0, 1fr);
    gap: 8px;
    align-items: start;
    padding: 6px 0;
    border-bottom: 1px solid var(--rule-soft);
  }
  .queue-row strong, .queue-row small {
    display: block;
    overflow-wrap: anywhere;
  }
  .queue-row strong {
    font: 600 0.72rem var(--font-sans);
  }
  .queue-row small {
    margin-top: 2px;
    color: var(--ink-muted);
    font: 0.66rem/1.35 var(--font-sans);
  }
  .queue-status {
    width: max-content;
    min-width: 35px;
    border-radius: 999px;
    background: var(--bg-subtle);
    padding: 3px 5px;
    text-align: center;
    color: var(--ink-muted);
    font: 600 0.57rem var(--font-mono);
  }
  .queue-status.ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .queue-status.error {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .queue-status.cancelled {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .result-box ul {
    margin: 6px 0 0 17px;
  }
</style>
