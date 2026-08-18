import type { TothApi } from '../api';
import { DEFAULT_MAX_UPLOAD_BYTES } from '../api/client';
import { errorMessage } from '../api/errors';
import type { IngestResponse } from '../api/types';

export type ImportFileStatus = 'queued' | 'uploading' | 'complete' | 'duplicate' | 'error' | 'cancelled';

export interface ImportQueueItem {
  id: number;
  file: File;
  name: string;
  status: ImportFileStatus;
  message: string;
  chunkStatus: string;
  result: IngestResponse | null;
}

export function createImportQueue(api: TothApi) {
  const state = $state({
    items: [] as ImportQueueItem[],
    running: false,
    cancelRequested: false
  });
  let controller: AbortController | undefined;
  let serial = 0;
  let maxUploadBytes = DEFAULT_MAX_UPLOAD_BYTES;

  function setMaxUploadBytes(bytes: number | undefined): void {
    if (bytes !== undefined && Number.isFinite(bytes) && bytes > 0 && bytes <= DEFAULT_MAX_UPLOAD_BYTES) maxUploadBytes = bytes;
  }

  async function start(files: File[], collectionId: number | null): Promise<{ completed: number; duplicates: number; errors: number; cancelled: number }> {
    if (state.running || !files.length) return summarize();
    const runSerial = ++serial;
    controller?.abort();
    controller = new AbortController();
    state.items = files.map((file, index) => ({
      id: Date.now() + index,
      file,
      name: relativeName(file),
      status: 'queued',
      message: '',
      chunkStatus: 'pending',
      result: null
    }));
    state.running = true;
    state.cancelRequested = false;

    for (const item of state.items) {
      if (runSerial !== serial || controller.signal.aborted) {
        item.status = 'cancelled';
        item.message = 'Cancelled before upload.';
        continue;
      }
      item.status = 'uploading';
      if (item.file.size > maxUploadBytes) {
        item.status = 'error';
        item.message = `File exceeds the ${formatBytes(maxUploadBytes)} limit.`;
        continue;
      }
      try {
        const lowerName = item.file.name.toLowerCase();
        if (lowerName.endsWith('.bib') || lowerName.endsWith('.bibtex')) {
          const content = await item.file.text();
          const result = await api.importExport.importText('bibtex', content, controller.signal);
          item.status = 'complete';
          item.message = `Imported ${result.imported_count} BibTeX reference(s).`;
          item.chunkStatus = 'ready';
          continue;
        } else if (lowerName.endsWith('.ris')) {
          const content = await item.file.text();
          const result = await api.importExport.importText('ris', content, controller.signal);
          item.status = 'complete';
          item.message = `Imported ${result.imported_count} RIS reference(s).`;
          item.chunkStatus = 'ready';
          continue;
        } else if (lowerName.endsWith('.csljson') || (lowerName.endsWith('.json') && !lowerName.endsWith('.schema.json'))) {
          const content = await item.file.text();
          const result = await api.importExport.importText('csljson', content, controller.signal);
          item.status = 'complete';
          item.message = `Imported ${result.imported_count} CSL-JSON reference(s).`;
          item.chunkStatus = 'ready';
          continue;
        }

        const result = await api.importExport.analyze(item.file, controller.signal);
        item.result = result;
        item.chunkStatus = result.chunk_status ?? 'pending';
        item.status = result.duplicates ? 'duplicate' : 'complete';
        item.message = [...result.warnings, result.chunk_status ? `Chunking ${result.chunk_status}.` : ''].filter(Boolean).join(' ');
        if (collectionId && result.item_id > 0) {
          try {
            await api.collections.add(collectionId, result.item_id, controller.signal);
          } catch (error: unknown) {
            item.status = 'error';
            item.message = `Imported, but collection assignment failed: ${errorMessage(error)}`;
          }
        }
        if (!result.duplicates && result.item_id > 0 && item.chunkStatus !== 'chunked') {
          void trackChunking(api, item, result.item_id, controller.signal);
        }
      } catch (error: unknown) {
        if (isAbortError(error) || controller.signal.aborted) {
          item.status = 'cancelled';
          item.message = 'Upload cancelled.';
          state.cancelRequested = true;
        } else {
          item.status = 'error';
          item.message = errorMessage(error);
        }
      }
    }

    if (runSerial === serial) {
      state.running = false;
      controller = undefined;
    }
    return summarize();
  }

  function cancel(): void {
    if (!state.running) return;
    state.cancelRequested = true;
    controller?.abort();
  }

  function clear(): void {
    if (!state.running) state.items = [];
  }

  function summarize() {
    return {
      completed: state.items.filter((item) => item.status === 'complete').length,
      duplicates: state.items.filter((item) => item.status === 'duplicate').length,
      errors: state.items.filter((item) => item.status === 'error').length,
      cancelled: state.items.filter((item) => item.status === 'cancelled').length
    };
  }

	return { state, start, cancel, clear, summarize, setMaxUploadBytes };
}

async function trackChunking(api: TothApi, item: ImportQueueItem, itemId: number, signal: AbortSignal): Promise<void> {
	for (let attempt = 0; attempt < 120 && !signal.aborted; attempt += 1) {
		await new Promise((resolve) => window.setTimeout(resolve, 1000));
		if (signal.aborted) return;
		try {
			const processing = await api.importExport.processing(itemId, signal);
			item.chunkStatus = processing.chunk_status;
			if (processing.chunk_status === 'chunked') {
				item.message = 'Metadata ready. Chunking complete.';
				return;
			}
			if (processing.chunk_status === 'failed') {
				item.status = 'complete';
				item.message = `Metadata saved (${processing.chunk_error || 'chunking failed; metadata only retained'}).`;
				return;
			}
			item.message = `Metadata ready. Chunking ${processing.chunk_status}.`;
		} catch (error: unknown) {
			if (isAbortError(error)) return;
			item.message = `Metadata ready. ${errorMessage(error)}`;
			return;
		}
	}
}

function formatBytes(bytes: number): string {
  if (bytes % (1024 * 1024) === 0) return `${bytes / (1024 * 1024)} MiB`;
  return `${Math.round(bytes / 1024)} KiB`;
}

function relativeName(file: File): string {
  const path = (file as File & { webkitRelativePath?: string }).webkitRelativePath;
  return path?.trim() || file.name;
}

function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}
