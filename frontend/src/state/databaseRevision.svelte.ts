import type { NibApi } from '../api';
import { errorMessage } from '../api/errors';

const POLL_MS = 750;

export function createDatabaseRevisionState(api: NibApi) {
  const state = $state({
    revision: null as number | null,
    error: ''
  });
  let controller: AbortController | undefined;
  let timer: number | undefined;
  let serial = 0;

  function start(onRevisionChanged: () => Promise<void>): void {
    stop();
    state.error = '';
    const pollSerial = ++serial;
    controller = new AbortController();
    void poll(pollSerial, onRevisionChanged);
  }

  async function poll(pollSerial: number, onRevisionChanged: () => Promise<void>): Promise<void> {
    if (pollSerial !== serial) return;
    try {
      const response = await api.health.databaseRevision(controller?.signal);
      if (pollSerial !== serial) return;
      const changed = state.revision !== null && state.revision !== response.revision;
      state.revision = response.revision;
      state.error = '';
      if (changed) await onRevisionChanged();
      if (pollSerial === serial) timer = window.setTimeout(() => void poll(pollSerial, onRevisionChanged), POLL_MS);
    } catch (error: unknown) {
      if (isAbortError(error) || pollSerial !== serial) return;
      state.error = errorMessage(error);
      timer = window.setTimeout(() => void poll(pollSerial, onRevisionChanged), POLL_MS * 2);
    }
  }

  function stop(): void {
    if (timer !== undefined) window.clearTimeout(timer);
    timer = undefined;
    controller?.abort();
    controller = undefined;
    serial += 1;
  }

  return { state, start, stop, dispose: stop };
}

function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}
