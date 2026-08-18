import type { ApiClient } from '../client';
import type { CiteResponse, ChunkQueueResponse, ExportResponse, ImportResponse } from '../types';

export function createImportExportResource(api: ApiClient) {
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
    queueChunking(itemId: number, signal?: AbortSignal) {
      return api.request<ChunkQueueResponse>(`/items/${itemId}/chunk`, { method: 'POST', signal });
    },
    processing(itemId: number, signal?: AbortSignal) {
      return api.request<import('../types').ProcessingState>(`/items/${itemId}/processing`, { signal });
    },
    export(format: 'bibtex' | 'ris' | 'csljson', itemIds: number[] = [], signal?: AbortSignal) {
      return api.request<ExportResponse>('/export', { method: 'POST', body: { format, item_ids: itemIds }, signal, timeoutMs: 10 * 60_000 });
    },
    cite(itemId: number, style: 'apa' | 'mla' | 'chicago', signal?: AbortSignal) {
      return api.request<CiteResponse>('/cite', { method: 'POST', body: { item_id: itemId, style }, signal });
    }
  };
}
