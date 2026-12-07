<script lang="ts">
  import { onMount } from 'svelte';
  import type { Snippet } from 'svelte';

  interface Props {
    sidebarOpen: boolean;
    inspectorOpen: boolean;
    sidebarWidth: number;
    inspectorWidth: number;
    onsidebarresize: (width: number) => void;
    oninspectorresize: (width: number) => void;
    children: Snippet;
  }
  let { sidebarOpen, inspectorOpen, sidebarWidth, inspectorWidth, onsidebarresize, oninspectorresize, children }: Props = $props();
  let resizing = $state<'sidebar' | 'inspector' | null>(null);

  function startResize(kind: 'sidebar' | 'inspector', event: PointerEvent): void {
    event.preventDefault();
    resizing = kind;
  }

  function handlePointerMove(event: PointerEvent): void {
    if (resizing === 'sidebar') onsidebarresize(event.clientX);
    if (resizing === 'inspector') oninspectorresize(window.innerWidth - event.clientX);
  }

  function stopResize(): void { resizing = null; }

  function handleResizeKey(kind: 'sidebar' | 'inspector', event: KeyboardEvent): void {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
    event.preventDefault();
    const direction = event.key === 'ArrowRight' ? 1 : -1;
    if (kind === 'sidebar') onsidebarresize(sidebarWidth + direction * 16);
    else oninspectorresize(inspectorWidth - direction * 16);
  }

  onMount(() => {
    window.addEventListener('pointermove', handlePointerMove);
    window.addEventListener('pointerup', stopResize);
    return () => {
      window.removeEventListener('pointermove', handlePointerMove);
      window.removeEventListener('pointerup', stopResize);
    };
  });
</script>

<div class="app-shell" class:sidebar-closed={!sidebarOpen} class:inspector-closed={!inspectorOpen} class:resizing style={`--sidebar-w:${sidebarWidth}px;--inspector-w:${inspectorWidth}px`}>
  {@render children()}
  {#if sidebarOpen}<button class="shell-resizer sidebar-resizer" type="button" aria-label="Resize library sidebar" onpointerdown={(event) => startResize('sidebar', event)} onkeydown={(event) => handleResizeKey('sidebar', event)}></button>{/if}
  {#if inspectorOpen}<button class="shell-resizer inspector-resizer" type="button" aria-label="Resize inspector pane" onpointerdown={(event) => startResize('inspector', event)} onkeydown={(event) => handleResizeKey('inspector', event)}></button>{/if}
</div>

<svelte:window onpointerup={stopResize} />

<style>
  .app-shell { position: relative; }
  .shell-resizer { position: absolute; z-index: 80; top: var(--header-h); bottom: var(--status-h); width: 7px; border: 0; background: transparent; padding: 0; cursor: col-resize; }
  .shell-resizer:hover, .shell-resizer:focus-visible, .app-shell.resizing .shell-resizer { background: var(--accent-soft); outline: 0; }
  .sidebar-resizer { left: calc(var(--sidebar-w) - 3px); }
  .inspector-resizer { right: calc(var(--inspector-w) - 3px); }
  @media (max-width: 920px) { .shell-resizer { display: none; } }
</style>
