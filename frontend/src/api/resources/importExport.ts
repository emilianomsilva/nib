import type { ApiTransport } from '../ipc';
import type { CiteResponse, ChunkQueueResponse, ExportResponse, ImportResponse, IndexRunResponse, IndexStatsResponse } from '../types';

export interface IndexPathsOptions {
  copy?: boolean;
  noEnrich?: boolean;
  force?: boolean;
  batchSize?: number;
  concurrency?: number;
}

export function createImportExportResource(api: ApiTransport) {
  return {
    importText(format: 'bibtex' | 'ris' | 'csljson', content: string, signal?: AbortSignal) {
      return api.request<ImportResponse>('/import', { method: 'POST', body: { format, content }, signal, timeoutMs: 10 * 60_000 });
    },
    ingest(file: File, signal?: AbortSignal) {
      const body = new FormData();
      body.append('file', file, file.name);
      return api.request<import('../types').IngestResponse>('/ingest', { method: 'POST', body, signal, timeoutMs: 10 * 60_000 });
    },
    analyze(file: File, signal?: AbortSignal) {
      const body = new FormData();
      body.append('file', file, file.name);
      return api.request<import('../types').IngestResponse>('/ingest/analyze', { method: 'POST', body, signal, timeoutMs: 10 * 60_000 });
    },
    indexPaths(paths: string[], options: IndexPathsOptions = {}, signal?: AbortSignal) {
      return api.request<IndexStatsResponse>('/index-paths', {
        method: 'POST',
        body: {
          paths,
          copy: options.copy ?? false,
          no_enrich: options.noEnrich ?? false,
          force: options.force ?? false,
          ...(options.batchSize === undefined ? {} : { batch_size: options.batchSize }),
          ...(options.concurrency === undefined ? {} : { concurrency: options.concurrency })
        },
        signal,
        timeoutMs: 30 * 60_000
      });
    },
    startIndexRun(paths: string[], options: IndexPathsOptions = {}, signal?: AbortSignal) {
      return api.request<IndexRunResponse>('/index-runs', {
        method: 'POST',
        body: {
          paths,
          copy: options.copy ?? false,
          no_enrich: options.noEnrich ?? false,
          force: options.force ?? false,
          ...(options.batchSize === undefined ? {} : { batch_size: options.batchSize }),
          ...(options.concurrency === undefined ? {} : { concurrency: options.concurrency })
        },
        signal,
        timeoutMs: 30 * 60_000
      });
    },
    indexRun(id: number, signal?: AbortSignal) {
      return api.request<IndexRunResponse>(`/index-runs/${id}`, { signal });
    },
    cancelIndexRun(id: number, signal?: AbortSignal) {
      return api.request<IndexRunResponse>(`/index-runs/${id}/cancel`, { method: 'POST', body: {}, signal });
    },
    queueChunking(itemId: number, signal?: AbortSignal) {
      return api.request<ChunkQueueResponse>(`/items/${itemId}/chunk`, { method: 'POST', signal });
    },
    processing(itemId: number, signal?: AbortSignal) {
      return api.request<import('../types').ProcessingState>(`/items/${itemId}/processing`, { signal });
    },
    export(format: 'bibtex' | 'zotero-bibtex' | 'ris' | 'csljson', itemIds: number[] = [], signal?: AbortSignal) {
      return api.request<ExportResponse>('/export', { method: 'POST', body: { format, item_ids: itemIds }, signal, timeoutMs: 10 * 60_000 });
    },
    backup(signal?: AbortSignal) {
      return api.request<Blob>('/backup/export', { responseType: 'blob', signal, timeoutMs: 30 * 60_000 });
    },
    cite(itemId: number, style: 'apa' | 'mla' | 'chicago', signal?: AbortSignal) {
      return api.request<CiteResponse>('/cite', { method: 'POST', body: { item_id: itemId, style }, signal });
    }
  };
}
