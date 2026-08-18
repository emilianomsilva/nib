<script lang="ts">
  import Icon from '../components/primitives/Icon.svelte';
  import type { DisplayTheme } from '../state/workspace.svelte';

  interface Props {
    query: string;
    theme: DisplayTheme;
    loading: boolean;
    onsearch: (value: string) => void;
    onadd: () => void;
    onimport: () => void;
    onsettings: () => void;
    ontogglesidebar: () => void;
    ontoggleinspector: () => void;
    ontheme: () => void;
  }

  let { query, theme, loading, onsearch, onadd, onimport, onsettings, ontogglesidebar, ontoggleinspector, ontheme }: Props = $props();
</script>

<header class="app-header">
  <div class="brand">
    <button class="btn icon ghost" type="button" aria-label="Toggle library sidebar" onclick={ontogglesidebar}><Icon name="menu" /></button>
    <div class="brand-mark" aria-hidden="true"><img src="/toth.png" alt="" /></div>
    <div class="brand-copy"><span class="brand-name">Toth</span><span class="brand-meta">Reference System</span></div>
  </div>

  <label class="header-search">
    <Icon name="search" size={15} />
    <span class="sr-only">Search library</span>
    <input value={query} autocomplete="off" spellcheck="false" placeholder="Search title, author, DOI, metadata, or full text…" oninput={(event) => onsearch((event.currentTarget as HTMLInputElement).value)} />
    <kbd class="shortcut-hint">⌘K</kbd>
  </label>

  <div class="header-actions">
    <button class="btn primary" type="button" onclick={onadd}><Icon name="plus" /><span class="desktop-only">Add</span></button>
    <button class="btn desktop-only" type="button" onclick={onimport}><Icon name="upload" /><span>Import</span></button>
    <button class="btn icon ghost desktop-only" type="button" aria-label="Toggle theme" onclick={ontheme}><Icon name={theme === 'dark' ? 'sun' : 'moon'} /></button>
    <button class="btn icon ghost desktop-only" type="button" aria-label="Settings" onclick={onsettings}><Icon name="settings" /></button>
    <button class="btn icon ghost" type="button" aria-label="Toggle inspector" onclick={ontoggleinspector}><Icon name="panel" /></button>
  </div>
  {#if loading}<div class="loading-line" aria-label="Loading"></div>{/if}
</header>
