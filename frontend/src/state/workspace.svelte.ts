export type WorkspaceMode = 'library' | 'search' | 'trash' | 'settings';
export type InspectorTab = 'details' | 'files' | 'notes' | 'organize' | 'enrich' | 'annotations' | 'citations';
export type DisplayTheme = 'light' | 'dark' | 'system';

export type LightPalette =
  | 'ivory-indigo'
  | 'soft-linen'
  | 'nordic-ice'
  | 'slate-gray'
  | 'warm-sepia'
  | 'matcha-tea'
  | 'rose-dawn';

export type DarkPalette =
  | 'nordic-night'
  | 'tokyo-midnight'
  | 'obsidian-black'
  | 'dracula-twilight'
  | 'solarized-dark'
  | 'gruvbox-dark'
  | 'emerald-dark'
  | 'slate-dark';

export type PaletteId = LightPalette | DarkPalette;

export type FontFamilyOption = 'sans' | 'serif' | 'humanist' | 'mono' | 'system';

const STORAGE_KEY = 'nib.workspace';

interface PersistedWorkspace {
  theme?: DisplayTheme;
  lightPalette?: LightPalette;
  darkPalette?: DarkPalette;
  palette?: PaletteId;
  view?: 'table' | 'cards';
  sidebarOpen?: boolean;
  inspectorOpen?: boolean;
  sidebarWidth?: number;
  inspectorWidth?: number;
  consoleHeight?: number;
  rowDensity?: 'comfortable' | 'compact';
  fontFamily?: FontFamilyOption;
  fontSize?: number;
}

function readPersisted(): PersistedWorkspace {
  if (typeof localStorage === 'undefined') return {};
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return {};
    const value: unknown = JSON.parse(raw);
    return typeof value === 'object' && value !== null ? (value as PersistedWorkspace) : {};
  } catch {
    return {};
  }
}

export const LIGHT_PALETTES: LightPalette[] = [
  'ivory-indigo',
  'soft-linen',
  'nordic-ice',
  'slate-gray',
  'warm-sepia',
  'matcha-tea',
  'rose-dawn'
];

export const DARK_PALETTES: DarkPalette[] = [
  'nordic-night',
  'tokyo-midnight',
  'obsidian-black',
  'dracula-twilight',
  'solarized-dark',
  'gruvbox-dark',
  'emerald-dark',
  'slate-dark'
];

export function isLightPalette(val: unknown): val is LightPalette {
  return typeof val === 'string' && LIGHT_PALETTES.includes(val as LightPalette);
}

export function isDarkPalette(val: unknown): val is DarkPalette {
  return typeof val === 'string' && DARK_PALETTES.includes(val as DarkPalette);
}

export function createWorkspaceState() {
  const persisted = readPersisted();

  const state = $state({
    mode: 'library' as WorkspaceMode,
    theme: persisted.theme ?? ('system' as DisplayTheme),
    lightPalette: isLightPalette(persisted.lightPalette)
      ? persisted.lightPalette
      : isLightPalette(persisted.palette)
        ? persisted.palette
        : ('ivory-indigo' as LightPalette),
    darkPalette: isDarkPalette(persisted.darkPalette)
      ? persisted.darkPalette
      : isDarkPalette(persisted.palette)
        ? persisted.palette
        : ('nordic-night' as DarkPalette),
    view: persisted.view ?? ('table' as 'table' | 'cards'),
    sidebarOpen: persisted.sidebarOpen ?? true,
    inspectorOpen: persisted.inspectorOpen ?? true,
    sidebarWidth: persisted.sidebarWidth ?? 238,
    inspectorWidth: persisted.inspectorWidth ?? 376,
    consoleHeight: persisted.consoleHeight ?? 260,
    rowDensity: persisted.rowDensity ?? ('comfortable' as 'comfortable' | 'compact'),
    fontFamily: persisted.fontFamily ?? ('sans' as FontFamilyOption),
    fontSize: persisted.fontSize ?? 14,
    inspectorTab: 'details' as InspectorTab
  });

  const resolvedTheme = $derived.by(() => {
    if (state.theme === 'system') {
      if (typeof window !== 'undefined' && window.matchMedia) {
        return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
      }
      return 'dark';
    }
    return state.theme;
  });

  const currentPalette = $derived.by(() => {
    return resolvedTheme === 'dark' ? state.darkPalette : state.lightPalette;
  });

  function persist(): void {
    if (typeof localStorage === 'undefined') return;
    const snapshot: PersistedWorkspace = {
      theme: state.theme,
      lightPalette: state.lightPalette,
      darkPalette: state.darkPalette,
      palette: currentPalette,
      view: state.view,
      sidebarOpen: state.sidebarOpen,
      inspectorOpen: state.inspectorOpen,
      sidebarWidth: state.sidebarWidth,
      inspectorWidth: state.inspectorWidth,
      consoleHeight: state.consoleHeight,
      rowDensity: state.rowDensity,
      fontFamily: state.fontFamily,
      fontSize: state.fontSize
    };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(snapshot));
  }

  function setTheme(theme: DisplayTheme): void {
    state.theme = theme;
    persist();
    applyTheme();
  }

  function setPalette(palette: PaletteId): void {
    if (isDarkPalette(palette)) {
      state.darkPalette = palette;
    } else if (isLightPalette(palette)) {
      state.lightPalette = palette;
    }
    persist();
    applyTheme();
  }

  function setFontFamily(family: FontFamilyOption): void {
    state.fontFamily = family;
    persist();
    applyTheme();
  }

  function setFontSize(size: number): void {
    state.fontSize = Math.max(12, Math.min(22, size));
    persist();
    applyTheme();
  }

  function applyTheme(): void {
    if (typeof document === 'undefined') return;
    const theme = resolvedTheme;
    const palette = theme === 'dark' ? state.darkPalette : state.lightPalette;

    document.documentElement.dataset['theme'] = theme;
    document.documentElement.dataset['palette'] = palette;
    document.documentElement.dataset['font'] = state.fontFamily;
    document.documentElement.style.setProperty('--fs-base', `${state.fontSize}px`);
  }

  function setMode(mode: WorkspaceMode): void {
    state.mode = mode;
  }

  function toggleSidebar(): void {
    state.sidebarOpen = !state.sidebarOpen;
    persist();
  }

  function toggleInspector(): void {
    state.inspectorOpen = !state.inspectorOpen;
    persist();
  }

  function setView(view: 'table' | 'cards'): void {
    state.view = view;
    persist();
  }

  function setRowDensity(density: 'comfortable' | 'compact'): void {
    state.rowDensity = density;
    persist();
  }

  function setSidebarWidth(width: number): void {
    state.sidebarWidth = Math.max(180, Math.min(420, width));
    persist();
  }

  function setInspectorWidth(width: number): void {
    state.inspectorWidth = Math.max(260, Math.min(600, width));
    persist();
  }

  function setConsoleHeight(height: number): void {
    state.consoleHeight = Math.max(120, Math.min(500, height));
    persist();
  }

  function setInspectorTab(tab: InspectorTab): void {
    state.inspectorTab = tab;
  }

  // Initial apply
  applyTheme();

  return {
    state,
    get resolvedTheme() {
      return resolvedTheme;
    },
    get palette() {
      return currentPalette;
    },
    persist,
    setTheme,
    setPalette,
    setFontFamily,
    setFontSize,
    setMode,
    toggleSidebar,
    toggleInspector,
    setView,
    setRowDensity,
    setSidebarWidth,
    setInspectorWidth,
    setConsoleHeight,
    setInspectorTab,
    setTab: setInspectorTab,
    applyTheme
  };
}

export type WorkspaceState = ReturnType<typeof createWorkspaceState>;
