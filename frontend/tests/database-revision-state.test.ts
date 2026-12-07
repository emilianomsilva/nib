import { afterEach, describe, expect, it, vi } from 'vitest';
import type { NibApi } from '../src/api';
import { createDatabaseRevisionState } from '../src/state/databaseRevision.svelte';

describe('database revision state', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('refreshes after an external database commit', async () => {
    vi.useFakeTimers();
    const revisions = [1, 2];
    const api = {
      health: {
        databaseRevision: vi.fn(async () => ({ revision: revisions.shift() ?? 2 }))
      }
    };
    const refresh = vi.fn(async () => undefined);
    const state = createDatabaseRevisionState(api as unknown as NibApi);

    state.start(refresh);
    await vi.advanceTimersByTimeAsync(0);
    expect(state.state.revision).toBe(1);
    expect(refresh).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(750);
    expect(state.state.revision).toBe(2);
    expect(refresh).toHaveBeenCalledOnce();

    state.dispose();
  });

  it('stops polling and aborts the current request', async () => {
    vi.useFakeTimers();
    let rejectRequest: ((error: unknown) => void) | undefined;
    const api = {
      health: {
        databaseRevision: vi.fn((_signal?: AbortSignal) => new Promise<{ revision: number }>((_, reject) => {
          rejectRequest = reject;
        }))
      }
    };
    const state = createDatabaseRevisionState(api as unknown as NibApi);

    state.start(async () => undefined);
    state.dispose();
    rejectRequest?.(new DOMException('aborted', 'AbortError'));
    await vi.advanceTimersByTimeAsync(2_000);

    expect(api.health.databaseRevision).toHaveBeenCalledOnce();
  });
});
