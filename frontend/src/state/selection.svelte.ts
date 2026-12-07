import type { NibApi } from '../api';
import { errorMessage } from '../api/errors';
import type { CanonicalMetadata, ItemSummary } from '../api/types';

export function createSelectionState(api: NibApi) {
  const state = $state({
    selectedId: null as number | null,
    selectedItem: null as ItemSummary | null,
    metadata: null as CanonicalMetadata | null,
    loading: false,
    metadataLoading: false,
    error: '',
    metadataError: '',
    conflict: false
  });
  let itemSerial = 0;
  let metadataSerial = 0;
  let itemController: AbortController | undefined;
  let metadataController: AbortController | undefined;

  async function select(id: number): Promise<void> {
    itemController?.abort();
    itemController = new AbortController();
    metadataController?.abort();
    metadataSerial += 1;
    const serial = ++itemSerial;
    state.selectedId = id;
    state.selectedItem = null;
    state.metadata = null;
    state.metadataLoading = false;
    state.error = '';
    state.metadataError = '';
    state.conflict = false;
    state.loading = true;
    try {
      const item = await api.items.get(id, itemController.signal);
      if (serial !== itemSerial) return;
      state.selectedItem = item;
    } catch (error: unknown) {
      if (!isAbortError(error) && serial === itemSerial) state.error = errorMessage(error);
    } finally {
      if (serial === itemSerial) state.loading = false;
    }
  }

  async function loadMetadata(force = false): Promise<void> {
    const id = state.selectedId;
    if (!id || state.metadataLoading || (!force && state.metadata)) return;
    metadataController?.abort();
    metadataController = new AbortController();
    const serial = ++metadataSerial;
    state.metadataLoading = true;
    state.metadataError = '';
    try {
      const metadata = await api.items.metadata(id, metadataController.signal);
      if (serial === metadataSerial && state.selectedId === id) state.metadata = metadata;
    } catch (error: unknown) {
      if (!isAbortError(error) && serial === metadataSerial) state.metadataError = errorMessage(error);
    } finally {
      if (serial === metadataSerial) state.metadataLoading = false;
    }
  }

  function setItem(item: ItemSummary): void {
    if (state.selectedId === item.id) state.selectedItem = item;
  }

  function setMetadata(metadata: CanonicalMetadata): void { state.metadata = metadata; }
  function clear(): void {
    itemController?.abort();
    metadataController?.abort();
    itemSerial += 1;
    metadataSerial += 1;
    state.selectedId = null;
    state.selectedItem = null;
    state.metadata = null;
    state.metadataLoading = false;
  }

  return { state, select, loadMetadata, setItem, setMetadata, clear };
}

function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}
