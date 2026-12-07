<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from '../../components/primitives/Icon.svelte';
  import Modal from '../../components/primitives/Modal.svelte';
  import type {
    DisplayTheme,
    PaletteId,
    FontFamilyOption
  } from '../../state/workspace.svelte';
import { libraryColumnDefinitions, MAX_LIBRARY_COLUMN_WIDTH, type LibraryColumnId } from '../../state/libraryView.svelte';
  import { shortcutDefinitions } from '../../lib/keyboard';

  export type SettingsSection = 'appearance' | 'library' | 'maintenance' | 'help';

  interface PaletteOption {
    id: PaletteId;
    name: string;
    description: string;
    swatches: [string, string, string];
  }

  const lightPalettes: PaletteOption[] = [
    { id: 'ivory-indigo', name: 'Ivory & Indigo', description: 'Warm ivory surfaces with scholarly royal blue ink.', swatches: ['#f7f4ec', '#3f4d91', '#fffefa'] },
    { id: 'soft-linen', name: 'Soft Linen', description: 'Warm natural linen with deep teal accents.', swatches: ['#f1eee6', '#24566b', '#fbfaf6'] },
    { id: 'nordic-ice', name: 'Nordic Frost', description: 'Pale glacier mineral surfaces with arctic blue accents.', swatches: ['#edf5f7', '#1e5b72', '#ffffff'] },
    { id: 'slate-gray', name: 'Modern Slate', description: 'Crisp editorial neutral grey with steel navy accents.', swatches: ['#edf0f2', '#253d68', '#ffffff'] },
    { id: 'warm-sepia', name: 'Warm Sepia', description: 'Antique manuscript paper with warm bronze accents.', swatches: ['#f5efe4', '#8c5a2b', '#faf6ee'] },
    { id: 'matcha-tea', name: 'Matcha Green', description: 'Calming botanical green with forest sage accents.', swatches: ['#eff4f0', '#2d663b', '#f7faf7'] },
    { id: 'rose-dawn', name: 'Rosé Dawn', description: 'Morning blush paper with copper rose accents.', swatches: ['#f8f1f1', '#873e4b', '#faf4f5'] }
  ];

  const darkPalettes: PaletteOption[] = [
    { id: 'nordic-night', name: 'Nordic Night', description: 'Deep slate navy with calm arctic cyan accents.', swatches: ['#1c2426', '#8bc0ce', '#283436'] },
    { id: 'tokyo-midnight', name: 'Tokyo Midnight', description: 'Obsidian purple-night with neon cyan & violet accents.', swatches: ['#16161e', '#7aa2f7', '#24283b'] },
    { id: 'obsidian-black', name: 'Obsidian OLED', description: 'Ultra deep black with sharp ice-blue highlights.', swatches: ['#090a0c', '#58a6ff', '#1a1e24'] },
    { id: 'dracula-twilight', name: 'Dracula Twilight', description: 'Rich gothic purple with vivid magenta & violet accents.', swatches: ['#191a21', '#bd93f9', '#313444'] },
    { id: 'solarized-dark', name: 'Solarized Dark', description: 'Deep cyan teal with vibrant emerald & gold accents.', swatches: ['#001e26', '#2aa198', '#073642'] },
    { id: 'gruvbox-dark', name: 'Gruvbox Dark', description: 'Warm retro espresso with terracotta & amber accents.', swatches: ['#1d2021', '#fe8019', '#3c3836'] },
    { id: 'emerald-dark', name: 'Emerald Forest', description: 'Deep spruce pine with luminous mint accents.', swatches: ['#0d1714', '#48c78e', '#1f362e'] },
    { id: 'slate-dark', name: 'Graphite Slate', description: 'Neutral charcoal slate with steel blue accents.', swatches: ['#121518', '#79b8ff', '#242a31'] }
  ];

  interface FontOption { id: FontFamilyOption; name: string; sample: string; description: string; }
  const fontFamilies: FontOption[] = [
    { id: 'sans', name: 'Modern Sans-Serif', sample: 'Aa Bb Gg 123', description: 'Clean, neutral, and highly legible for tables & headers.' },
    { id: 'serif', name: 'Academic Serif', sample: 'Aa Bb Gg 123', description: 'Classic editorial book typography for long-form scholarship.' },
    { id: 'humanist', name: 'Humanist Sans', sample: 'Aa Bb Gg 123', description: 'Elegant letterforms with subtle stroke variation (Optima / Candara).' },
    { id: 'mono', name: 'Technical Monospace', sample: 'Aa Bb Gg 123', description: 'Fixed-width engineering layout with high character distinction.' },
    { id: 'system', name: 'System Default', sample: 'Aa Bb Gg 123', description: 'Native operating system system-ui font.' }
  ];

  const fontPresets = [
    { label: 'Small', size: 13 },
    { label: 'Default', size: 14 },
    { label: 'Medium', size: 16 },
    { label: 'Large', size: 18 },
    { label: 'Extra Large', size: 20 }
  ];

  interface Props {
    theme: DisplayTheme;
    palette: PaletteId;
    fontFamily: FontFamilyOption;
    fontSize: number;
    view: 'table' | 'cards';
    rowDensity: 'comfortable' | 'compact';
    columns: LibraryColumnId[];
    widths: Record<LibraryColumnId, number>;
    initialTab?: SettingsSection;
    ontheme: (theme: DisplayTheme) => void;
    onpalette: (palette: PaletteId) => void;
    onfontfamily: (family: FontFamilyOption) => void;
    onfontsize: (size: number) => void;
    onview: (view: 'table' | 'cards') => void;
    ondensity: (density: 'comfortable' | 'compact') => void;
    oncolumn: (id: LibraryColumnId, visible: boolean) => void;
    onwidth: (id: LibraryColumnId, width: number) => void;
    onresetcolumns: () => void;
    onlookup: () => void;
    onduplicates: () => void;
    onfilenames: () => void;
    onjobs: () => void;
    onrebuild: () => void;
    onpurge: () => void;
    onstatus: () => void;
    onconsole: () => void;
    onclose: () => void;
  }

  let {
    theme,
    palette,
    fontFamily,
    fontSize,
    view,
    rowDensity,
    columns,
    widths,
    initialTab = 'appearance',
    ontheme,
    onpalette,
    onfontfamily,
    onfontsize,
    onview,
    ondensity,
    oncolumn,
    onwidth,
    onresetcolumns,
    onlookup,
    onduplicates,
    onfilenames,
    onjobs,
    onrebuild,
    onpurge,
    onstatus,
    onconsole,
    onclose
  }: Props = $props();

  let activeTab = $state<SettingsSection>('appearance');
  $effect(() => {
    activeTab = initialTab;
  });
  let purgeCountdown = $state<number | null>(null);
  let purgeTimer: ReturnType<typeof setInterval> | null = null;

  function beginPurgeConfirmation(): void {
    if (purgeCountdown !== null) return;
    purgeCountdown = 5;
    purgeTimer = setInterval(() => {
      if (purgeCountdown === null || purgeCountdown <= 1) {
        purgeCountdown = 0;
        if (purgeTimer !== null) {
          clearInterval(purgeTimer);
          purgeTimer = null;
        }
      } else {
        purgeCountdown -= 1;
      }
    }, 1000);
  }

  function cancelPurgeConfirmation(): void {
    if (purgeTimer !== null) {
      clearInterval(purgeTimer);
      purgeTimer = null;
    }
    purgeCountdown = null;
  }

  function confirmPurge(): void {
    if (purgeCountdown !== 0) return;
    cancelPurgeConfirmation();
    onpurge();
  }

  onDestroy(cancelPurgeConfirmation);

  const isDarkMode = $derived.by(() => {
    if (theme === 'system') {
      if (typeof window !== 'undefined' && window.matchMedia) {
        return window.matchMedia('(prefers-color-scheme: dark)').matches;
      }
      return true;
    }
    return theme === 'dark';
  });

  const visiblePalettes = $derived(isDarkMode ? darkPalettes : lightPalettes);
</script>

<Modal title="Preferences" open={true} onclose={onclose} wide={true}>
  <div class="settings-layout">
    <aside class="settings-nav" aria-label="Settings sections">
      <button
        class="nav-tab"
        class:active={activeTab === 'appearance'}
        type="button"
        onclick={() => (activeTab = 'appearance')}
      >
        <Icon name="sun" size={14} />
        <span>Appearance</span>
      </button>
      <button
        class="nav-tab"
        class:active={activeTab === 'library'}
        type="button"
        onclick={() => (activeTab = 'library')}
      >
        <Icon name="columns" size={14} />
        <span>Library</span>
      </button>
      <button
        class="nav-tab"
        class:active={activeTab === 'maintenance'}
        type="button"
        onclick={() => (activeTab = 'maintenance')}
      >
        <Icon name="settings" size={14} />
        <span>Maintenance</span>
      </button>
      <button
        class="nav-tab"
        class:active={activeTab === 'help'}
        type="button"
        onclick={() => (activeTab = 'help')}
      >
        <Icon name="note" size={14} />
        <span>Shortcuts</span>
      </button>
    </aside>

    <div class="settings-body">
      {#if activeTab === 'appearance'}
        <section class="settings-section">
          <div class="panel-label">Theme & Surface Palette</div>
          <div class="field">
            <label for="theme-setting">Display Theme</label>
            <select
              id="theme-setting"
              value={theme}
              onchange={(event) => ontheme((event.currentTarget as HTMLSelectElement).value as DisplayTheme)}
            >
              <option value="system">System Default</option>
              <option value="dark">Dark Mode (Escuro)</option>
              <option value="light">Light Mode (Claro)</option>
            </select>
          </div>

          <div class="palette-header" style="margin-top: 14px;">
            <strong>{isDarkMode ? 'Dark Palettes' : 'Light Palettes'}</strong>
            <small>Showing {visiblePalettes.length} curated themes for {isDarkMode ? 'dark' : 'light'} mode</small>
          </div>

          <div class="palette-grid" style="margin-top: 8px;">
            {#each visiblePalettes as option (option.id)}
              <button
                class:selected={palette === option.id}
                class="palette-card"
                type="button"
                aria-pressed={palette === option.id}
                onclick={() => onpalette(option.id)}
              >
                <span class="swatches">
                  {#each option.swatches as swatch}
                    <span style={`background:${swatch}`}></span>
                  {/each}
                </span>
                <strong>{option.name}</strong>
                <small>{option.description}</small>
              </button>
            {/each}
          </div>
        </section>

        <section class="settings-section">
          <div class="panel-label">Interface Typography & Font Family</div>
          <div class="font-grid">
            {#each fontFamilies as font (font.id)}
              <button
                class:selected={fontFamily === font.id}
                class="font-card"
                type="button"
                aria-pressed={fontFamily === font.id}
                onclick={() => onfontfamily(font.id)}
              >
                <div class={`font-sample font-sample-${font.id}`}>{font.sample}</div>
                <strong>{font.name}</strong>
                <small>{font.description}</small>
              </button>
            {/each}
          </div>
        </section>

        <section class="settings-section">
          <div class="panel-label">Text Size & UI Scale</div>
          <div class="size-control-row">
            <input
              type="range"
              min="12"
              max="22"
              step="1"
              value={fontSize}
              aria-label="Interface font size"
              oninput={(event) => onfontsize(Number((event.currentTarget as HTMLInputElement).value))}
            />
            <span class="size-badge">{fontSize}px</span>
          </div>
          <div class="preset-buttons">
            {#each fontPresets as preset}
              <button
                class:active={fontSize === preset.size}
                class="btn ghost preset-btn"
                type="button"
                onclick={() => onfontsize(preset.size)}
              >
                {preset.label} ({preset.size}px)
              </button>
            {/each}
          </div>
          <p class="soft">Scales the entire interface proportionally using root rem dimensions.</p>
        </section>

        <section class="settings-section">
          <div class="panel-label">Workspace Density</div>
          <div class="field">
            <label for="density-setting">Row density</label>
            <select
              id="density-setting"
              value={rowDensity}
              onchange={(event) => ondensity((event.currentTarget as HTMLSelectElement).value as 'comfortable' | 'compact')}
            >
              <option value="comfortable">Comfortable</option>
              <option value="compact">Compact</option>
            </select>
          </div>
        </section>

      {:else if activeTab === 'library'}
        <section class="settings-section">
          <div class="panel-label">Library presentation</div>
          <div class="field">
            <label for="view-setting">Default view</label>
            <select
              id="view-setting"
              value={view}
              onchange={(event) => onview((event.currentTarget as HTMLSelectElement).value as 'table' | 'cards')}
            >
              <option value="table">Table</option>
              <option value="cards">Cards</option>
            </select>
          </div>
          <p class="soft">Table columns, widths, sort order, and filters are saved locally in this workspace.</p>
        </section>

        <section class="settings-section">
          <div class="panel-label">Visible columns and widths</div>
          {#each libraryColumnDefinitions as column (column.id)}
            <div class="column-setting">
              <label>
                <input
                  type="checkbox"
                  checked={columns.includes(column.id)}
                  onchange={(event) => oncolumn(column.id, (event.currentTarget as HTMLInputElement).checked)}
                />
                {column.label}
              </label>
              <input
                type="range"
                min={column.minWidth}
                max={MAX_LIBRARY_COLUMN_WIDTH}
                step="4"
                value={widths[column.id]}
                aria-label={`${column.label} column width`}
                oninput={(event) => onwidth(column.id, Number((event.currentTarget as HTMLInputElement).value))}
              />
              <output>{widths[column.id]}px</output>
            </div>
          {/each}
          <div class="actions-row">
            <button class="btn secondary" type="button" onclick={onresetcolumns}>Reset column layout</button>
          </div>
        </section>

      {:else if activeTab === 'maintenance'}
        <section class="settings-section">
          <div class="panel-label">Maintenance and diagnostics</div>
          <div class="grid-actions">
            <button class="btn" type="button" onclick={onlookup}>Open metadata lookup</button>
            <button class="btn" type="button" onclick={onduplicates}>Review duplicates</button>
            <button class="btn" type="button" onclick={onfilenames}>Proposal review</button>
             <button class="btn" type="button" onclick={onjobs}>View background jobs</button>
             <button class="btn" type="button" onclick={onrebuild}>Rebuild FTS5 search index</button>
             {#if purgeCountdown === null}
               <button class="btn danger" type="button" onclick={beginPurgeConfirmation}>Purge database</button>
             {:else}
               <div class="purge-confirmation" role="alertdialog" aria-labelledby="purge-confirm-title" aria-describedby="purge-confirm-description">
                 <strong id="purge-confirm-title">Purge the entire database?</strong>
                 <p id="purge-confirm-description">This permanently removes references, chunks, collections, tags, jobs, and managed blobs. Original external files are kept.</p>
                 <div class="purge-confirm-actions">
                   <button class="btn secondary" type="button" onclick={cancelPurgeConfirmation}>Cancel</button>
                   <button class="btn danger" type="button" disabled={purgeCountdown > 0} onclick={confirmPurge}>
                     {purgeCountdown > 0 ? `Confirm in ${purgeCountdown}s` : 'Confirm purge'}
                   </button>
                 </div>
               </div>
             {/if}
             <p class="control-note danger-note">Purge permanently removes the database contents and managed blobs. Original external files are kept.</p>
             <button class="btn" type="button" onclick={onstatus}>System health report</button>
            <button class="btn" type="button" onclick={onconsole}>Open diagnostic console</button>
          </div>
        </section>

      {:else if activeTab === 'help'}
        <section class="settings-section">
          <div class="panel-label">Keyboard navigation & shortcuts</div>
          <table class="shortcuts-table">
            <thead>
              <tr>
                <th>Action</th>
                <th>Shortcut</th>
              </tr>
            </thead>
            <tbody>
              {#each shortcutDefinitions as sc}
                <tr>
                  <td>{sc.description}</td>
                  <td><kbd>{sc.keys}</kbd></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/if}
    </div>
  </div>
</Modal>

<style>
  .settings-layout {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    min-height: 440px;
    max-height: 70vh;
  }
  .settings-nav {
    border-right: 1px solid var(--rule);
    padding: 14px 8px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    background: var(--bg-subtle);
  }
  .nav-tab {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-soft);
    font: 550 .75rem var(--font-sans);
    cursor: pointer;
    text-align: left;
  }
  .nav-tab:hover {
    background: var(--surface-hover);
    color: var(--ink);
  }
  .nav-tab.active {
    background: var(--surface-selected);
    color: var(--accent);
    font-weight: 650;
  }
  .settings-body {
    padding: 16px 20px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .settings-section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .panel-label {
    font: 700 .68rem var(--font-mono);
    text-transform: uppercase;
    letter-spacing: .08em;
    color: var(--accent);
  }
  .palette-header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    font-size: 0.76rem;
  }
  .palette-header small {
    color: var(--ink-muted);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .field label {
    font: 550 .74rem var(--font-sans);
    color: var(--ink);
  }
  .field select {
    height: 30px;
    padding: 0 8px;
    border: 1px solid var(--rule);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--ink);
    font: .74rem var(--font-sans);
  }
  .palette-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 8px;
  }
  .palette-card {
    min-width: 0;
    display: grid;
    gap: 5px;
    border: 1px solid var(--rule);
    border-radius: var(--radius-sm);
    background: var(--surface);
    padding: 9px;
    color: var(--ink);
    text-align: left;
    cursor: pointer;
  }
  .palette-card:hover,
  .palette-card.selected {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .palette-card strong {
    font: 650 .74rem var(--font-sans);
  }
  .palette-card small {
    color: var(--ink-muted);
    font: .64rem/1.35 var(--font-sans);
  }
  .swatches {
    display: flex;
    height: 8px;
    border-radius: 99px;
    overflow: hidden;
    margin-bottom: 3px;
  }
  .swatches span {
    flex: 1;
  }
  .font-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
    gap: 8px;
  }
  .font-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px;
    border: 1px solid var(--rule);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--ink);
    text-align: left;
    cursor: pointer;
  }
  .font-card:hover,
  .font-card.selected {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .font-card strong {
    font: 600 0.74rem var(--font-sans);
  }
  .font-card small {
    color: var(--ink-muted);
    font: 0.64rem/1.3 var(--font-sans);
  }
  .font-sample {
    font-size: 1.05rem;
    font-weight: 600;
    margin-bottom: 2px;
    color: var(--accent);
  }
  .font-sample-sans { font-family: 'Inter', system-ui, sans-serif; }
  .font-sample-serif { font-family: 'Palatino', Georgia, serif; }
  .font-sample-humanist { font-family: 'Optima', Calibri, sans-serif; }
  .font-sample-mono { font-family: 'SF Mono', Consolas, monospace; }
  .font-sample-system { font-family: system-ui, -apple-system, sans-serif; }
  .size-control-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .size-control-row input[type="range"] {
    flex: 1;
    height: 6px;
    cursor: pointer;
    accent-color: var(--accent);
  }
  .size-badge {
    font: 700 0.76rem var(--font-mono);
    color: var(--accent);
    background: var(--surface-raised);
    border: 1px solid var(--rule);
    padding: 2px 8px;
    border-radius: var(--radius-sm);
    min-width: 40px;
    text-align: center;
  }
  .preset-buttons {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 4px;
  }
  .preset-btn {
    font-size: 0.68rem;
    height: 24px;
    padding: 0 8px;
    border: 1px solid var(--rule);
    border-radius: var(--radius-sm);
  }
  .preset-btn.active {
    background: var(--accent-soft);
    border-color: var(--accent-line);
    color: var(--accent);
    font-weight: 600;
  }
  .column-setting {
    display: grid;
    grid-template-columns: 140px 1fr 50px;
    align-items: center;
    gap: 12px;
    font: .74rem var(--font-sans);
  }
  .column-setting label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .column-setting input[type="range"] {
    accent-color: var(--accent);
  }
  .column-setting output {
    font: .68rem var(--font-mono);
    color: var(--ink-muted);
    text-align: right;
  }
  .actions-row {
    display: flex;
    gap: 8px;
    margin-top: 6px;
  }
  .grid-actions {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 8px;
  }
  .danger-note { color: var(--danger); font-size: .68rem; }
  .shortcuts-table {
    width: 100%;
    border-collapse: collapse;
    font: .74rem var(--font-sans);
  }
  .shortcuts-table th,
  .shortcuts-table td {
    padding: 6px 8px;
    text-align: left;
    border-bottom: 1px solid var(--rule-soft);
  }
  .shortcuts-table th {
    font-weight: 650;
    color: var(--ink-muted);
  }
  kbd {
    display: inline-block;
    padding: 2px 6px;
    font: .66rem var(--font-mono);
    background: var(--surface-raised);
    border: 1px solid var(--rule);
    border-radius: var(--radius-sm);
    color: var(--ink);
  }
  .soft {
    font: .7rem/1.4 var(--font-sans);
    color: var(--ink-muted);
    margin: 0;
  }
</style>
