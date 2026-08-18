import type { ApiClient } from '../client';
import type { Attachment, AttachmentUploadResult, Chunk, ChunkPage } from '../types';
import { query } from '../client';

export function createAttachmentsResource(api: ApiClient) {
  return {
    list(itemId: number, signal?: AbortSignal) { return api.request<Attachment[]>(`/items/${itemId}/attachments`, { signal }); },
    upload(itemId: number, file: File, signal?: AbortSignal) {
      const body = new FormData();
      body.append('file', file, file.name);
      return api.request<AttachmentUploadResult>(`/items/${itemId}/attachments`, { method: 'POST', body, signal, timeoutMs: 10 * 60_000 });
    },
    get(id: number, signal?: AbortSignal) { return api.request<Attachment>(`/attachments/${id}`, { signal }); },
    fileUrl(id: number) { return api.url(`/attachments/${id}/file`); },
    open(id: number, signal?: AbortSignal) { return api.request<null>(`/attachments/${id}/open`, { method: 'POST', signal }); },
    remove(id: number, signal?: AbortSignal) { return api.request<null>(`/attachments/${id}`, { method: 'DELETE', signal }); },
    chunks(itemId: number, after = 0, limit = 40, signal?: AbortSignal) {
      return api.request<ChunkPage>(`/items/${itemId}/chunks${query({ after, limit })}`, { signal });
    },
    chunk(id: number, signal?: AbortSignal) { return api.request<Chunk>(`/chunks/${id}`, { signal }); }
  };
}
