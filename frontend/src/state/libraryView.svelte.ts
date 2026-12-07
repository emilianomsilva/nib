export type LibraryColumnId = 'title' | 'authors' | 'year' | 'type' | 'journal' | 'tags' | 'doi' | 'publisher' | 'created' | 'updated';
export const MAX_LIBRARY_COLUMN_WIDTH = 640;

export interface LibraryColumnDefinition {
  id: LibraryColumnId;
  label: string;
  width: number;
  minWidth: number;
  sort?: 'title' | 'author' | 'year' | 'document_type' | 'journal' | 'publisher' | 'created_at' | 'updated_at';
}

export const libraryColumnDefinitions: LibraryColumnDefinition[] = [
  { id: 'title', label: 'Title', width: 320, minWidth: 220, sort: 'title' },
  { id: 'authors', label: 'Authors', width: 220, minWidth: 150, sort: 'author' },
  { id: 'year', label: 'Year', width: 84, minWidth: 64, sort: 'year' },
  { id: 'type', label: 'Type', width: 160, minWidth: 120, sort: 'document_type' },
  { id: 'journal', label: 'Journal', width: 190, minWidth: 140, sort: 'journal' },
  { id: 'tags', label: 'Tags', width: 190, minWidth: 130 },
  { id: 'doi', label: 'DOI', width: 190, minWidth: 140 },
  { id: 'publisher', label: 'Publisher', width: 170, minWidth: 130, sort: 'publisher' },
  { id: 'created', label: 'Created', width: 132, minWidth: 112, sort: 'created_at' },
  { id: 'updated', label: 'Updated', width: 132, minWidth: 112, sort: 'updated_at' }
];

export const defaultLibraryColumns: LibraryColumnId[] = ['title', 'authors', 'journal', 'year', 'type', 'tags'];

const STORAGE_KEY = 'nib.library-view';

type PersistedLibraryView = {
  visibleColumns?: unknown;
  widths?: unknown;
};

export function createLibraryViewState() {
  const persisted = readPersisted();
  const state = $state({
    visibleColumns: persisted.visibleColumns,
    widths: persisted.widths
  });

  function persist(): void {
    if (typeof localStorage === 'undefined') return;
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ visibleColumns: state.visibleColumns, widths: state.widths }));
  }

  function setColumnVisible(id: LibraryColumnId, visible: boolean): void {
    if (visible && !state.visibleColumns.includes(id)) state.visibleColumns = [...state.visibleColumns, id];
    if (!visible && state.visibleColumns.length > 1) state.visibleColumns = state.visibleColumns.filter((column) => column !== id);
    persist();
  }

  function setColumnWidth(id: LibraryColumnId, width: number): void {
    const definition = libraryColumnDefinitions.find((column) => column.id === id);
    if (!definition) return;
    state.widths = { ...state.widths, [id]: clamp(width, definition.minWidth, MAX_LIBRARY_COLUMN_WIDTH) };
    persist();
  }

  function reset(): void {
    state.visibleColumns = [...defaultLibraryColumns];
    state.widths = defaultWidths();
    persist();
  }

  return { state, setColumnVisible, setColumnWidth, reset };
}

export function defaultWidths(): Record<LibraryColumnId, number> {
  return Object.fromEntries(libraryColumnDefinitions.map((column) => [column.id, column.width])) as Record<LibraryColumnId, number>;
}

function readPersisted(): { visibleColumns: LibraryColumnId[]; widths: Record<LibraryColumnId, number> } {
  const fallback = { visibleColumns: [...defaultLibraryColumns], widths: defaultWidths() };
  if (typeof localStorage === 'undefined') return fallback;
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as PersistedLibraryView;
    const visibleColumns = Array.isArray(parsed.visibleColumns)
      ? parsed.visibleColumns.filter((id): id is LibraryColumnId => libraryColumnDefinitions.some((column) => column.id === id))
      : fallback.visibleColumns;
    const widths = { ...fallback.widths };
    if (typeof parsed.widths === 'object' && parsed.widths !== null) {
      for (const definition of libraryColumnDefinitions) {
        const value = (parsed.widths as Record<string, unknown>)[definition.id];
        if (typeof value === 'number' && Number.isFinite(value)) widths[definition.id] = clamp(value, definition.minWidth, MAX_LIBRARY_COLUMN_WIDTH);
      }
    }
    return { visibleColumns: visibleColumns.length ? visibleColumns : fallback.visibleColumns, widths };
  } catch {
    return fallback;
  }
}

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, Math.round(value)));
}
