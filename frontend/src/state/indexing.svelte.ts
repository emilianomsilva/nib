import type { NibApi } from '../api';
import { errorMessage } from '../api/errors';
import type { IndexPathsOptions } from '../api/resources/importExport';
import type { IndexRunResponse } from '../api/types';

const POLL_MS = 350;

export function createIndexingState(api: NibApi) {
  const state = $state({
    run: null as IndexRunResponse | null,
    error: ''
  });
  let controller: AbortController | undefined;
  let timer: number | undefined;
  let serial = 0;

  async function start(paths: string[], options: IndexPathsOptions = {}): Promise<IndexRunResponse> {
    stopPolling();
    state.error = '';
    const run = await api.importExport.startIndexRun(paths, options);
    const runSerial = ++serial;
    controller = new AbortController();
    state.run = run;
    void poll(run.id, runSerial);
    return run;
  }

  async function poll(id: number, runSerial: number): Promise<void> {
    if (runSerial !== serial) return;
    try {
      const run = await api.importExport.indexRun(id, controller?.signal);
      if (runSerial !== serial) return;
      state.run = run;
      if (isTerminal(run.status)) {
        stopPolling();
        return;
      }
      timer = window.setTimeout(() => void poll(id, runSerial), POLL_MS);
    } catch (error: unknown) {
      if (isAbortError(error) || runSerial !== serial) return;
      state.error = errorMessage(error);
      timer = window.setTimeout(() => void poll(id, runSerial), POLL_MS * 2);
    }
  }

  async function cancel(): Promise<void> {
    const run = state.run;
    if (!run || !isActive(run.status)) return;
    try {
      state.run = await api.importExport.cancelIndexRun(run.id, controller?.signal);
    } catch (error: unknown) {
      state.error = errorMessage(error);
    }
  }

  function clear(): void {
    if (state.run && isActive(state.run.status)) return;
    state.run = null;
    state.error = '';
  }

  function stopPolling(): void {
    if (timer !== undefined) window.clearTimeout(timer);
    timer = undefined;
    controller?.abort();
    controller = undefined;
    serial += 1;
  }

  function dispose(): void {
    stopPolling();
  }

  return { state, start, cancel, clear, dispose };
}

function isActive(status: IndexRunResponse['status']): boolean {
  return status === 'queued' || status === 'running' || status === 'cancelling';
}

function isTerminal(status: IndexRunResponse['status']): boolean {
  return !isActive(status);
}

function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}
