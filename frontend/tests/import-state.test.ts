import { describe, expect, it, vi } from 'vitest';
import type { TothApi } from '../src/api';
import { createImportQueue } from '../src/state/import.svelte';

function ingestResult(file: File, duplicate = false) {
  return { job_id: 1, document_id: 2, item_id: duplicate ? 7 : 8, sha256: file.name, title: file.name, metadata: null, warnings: [], duplicates: duplicate, chunk_count: 1, section_count: 1, chunk_status: duplicate ? 'chunked' : 'queued' };
}

describe('import queue', () => {
  it('uploads files sequentially, preserves folder names, and assigns a collection', async () => {
    const order: string[] = [];
    const api = {
      importExport: {
        analyze: vi.fn(async (file: File) => { order.push(file.name); return ingestResult(file, file.name === 'duplicate.pdf'); }),
        processing: vi.fn(async () => ({ document_id: 2, item_id: 8, metadata_status: 'ready', chunk_status: 'chunked', updated_at: '' }))
      },
      collections: { add: vi.fn(async () => ({ status: 'added' })) }
    };
    const queue = createImportQueue(api as unknown as TothApi);
    const first = new File(['one'], 'one.pdf');
    Object.defineProperty(first, 'webkitRelativePath', { value: 'papers/one.pdf' });
    const second = new File(['two'], 'duplicate.pdf');

    const summary = await queue.start([first, second], 42);

    expect(order).toEqual(['one.pdf', 'duplicate.pdf']);
    expect(api.collections.add).toHaveBeenCalledTimes(2);
    expect(api.collections.add).toHaveBeenCalledWith(42, 8, expect.any(AbortSignal));
    expect(queue.state.items[0]?.name).toBe('papers/one.pdf');
    expect(queue.state.items[1]?.status).toBe('duplicate');
    expect(summary).toMatchObject({ completed: 1, duplicates: 1, errors: 0, cancelled: 0 });
    expect(queue.state.running).toBe(false);
  });

  it('cancels the active request and marks the remaining files cancelled', async () => {
    const api = {
      importExport: { analyze: vi.fn((_file: File, signal?: AbortSignal) => new Promise((_resolve, reject) => signal?.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError')), { once: true }))) },
      collections: { add: vi.fn() }
    };
    const queue = createImportQueue(api as unknown as TothApi);
    const request = queue.start([new File(['one'], 'one.pdf'), new File(['two'], 'two.pdf')], null);
    await Promise.resolve();
    queue.cancel();
    const summary = await request;

    expect(summary.cancelled).toBe(2);
    expect(queue.state.items.every((item) => item.status === 'cancelled')).toBe(true);
    expect(queue.state.cancelRequested).toBe(true);
  });

  it('uses the health-provided upload limit for preflight rejection', async () => {
    const api = {
      importExport: { analyze: vi.fn() },
      collections: { add: vi.fn() }
    };
    const queue = createImportQueue(api as unknown as TothApi);
    queue.setMaxUploadBytes(1);

    await queue.start([new File(['too large'], 'large.pdf')], null);

    expect(api.importExport.analyze).not.toHaveBeenCalled();
    expect(queue.state.items[0]?.status).toBe('error');
  });
});
