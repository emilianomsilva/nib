import { afterEach, describe, expect, it, vi } from 'vitest';
import type { NibApi } from '../src/api';
import { createIndexingState } from '../src/state/indexing.svelte';

function run(status: 'queued' | 'running' | 'cancelling' | 'completed' | 'cancelled' | 'failed') {
  return {
    id: 9,
    status,
    phase: status === 'completed' ? 'complete' : 'extracting',
    current_path: status === 'completed' ? null : '/papers/current.pdf',
    total_discovered: 2,
    processed_documents: status === 'completed' ? 2 : 1,
    indexed_documents: status === 'completed' ? 2 : 1,
    skipped_documents: 0,
    ignored_files: 0,
    indexed_chunks: status === 'completed' ? 4 : 1,
    errors: [],
    events: ['Extracting /papers/current.pdf']
  };
}

describe('background indexing state', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('starts immediately and polls until completion', async () => {
    vi.useFakeTimers();
    let pollCount = 0;
    const api = {
      importExport: {
        startIndexRun: vi.fn(async () => run('queued')),
        indexRun: vi.fn(async () => {
          pollCount += 1;
          return run(pollCount > 2 ? 'completed' : 'running');
        }),
        cancelIndexRun: vi.fn()
      }
    };
    const indexing = createIndexingState(api as unknown as NibApi);

    await indexing.start(['/papers']);
    expect(indexing.state.run?.status).toBe('queued');

    await vi.advanceTimersByTimeAsync(350);
    expect(indexing.state.run?.status).toBe('running');
    await vi.advanceTimersByTimeAsync(350);
    expect(indexing.state.run?.status).toBe('completed');
    expect(indexing.state.run?.indexed_documents).toBe(2);
  });

  it('requests cancellation without stopping status polling', async () => {
    const api = {
      importExport: {
        startIndexRun: vi.fn(async () => run('running')),
        indexRun: vi.fn(async () => run('cancelling')),
        cancelIndexRun: vi.fn(async () => run('cancelling'))
      }
    };
    const indexing = createIndexingState(api as unknown as NibApi);

    await indexing.start(['/papers']);
    await indexing.cancel();

    expect(api.importExport.cancelIndexRun).toHaveBeenCalledWith(9, expect.any(AbortSignal));
    expect(indexing.state.run?.status).toBe('cancelling');
  });
});
