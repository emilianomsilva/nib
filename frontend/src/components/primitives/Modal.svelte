<script lang="ts">
  import { onMount } from 'svelte';
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props {
    open?: boolean;
    title: string;
    wide?: boolean;
    children: Snippet;
    footer?: Snippet;
    onclose?: () => void;
  }

  let { open = $bindable(false), title, wide = false, children, footer, onclose }: Props = $props();
  let dialogElement = $state<HTMLElement | undefined>();
  let previousFocus: HTMLElement | null = null;

  function close(): void {
    open = false;
    onclose?.();
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
      return;
    }
    if (event.key === 'Tab' && dialogElement) {
      const focusable = [...dialogElement.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])')];
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last?.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first?.focus();
      }
    }
  }

  onMount(() => {
    previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialogElement?.querySelector<HTMLElement>('input, textarea, select, button')?.focus();
    return () => { if (previousFocus?.isConnected) previousFocus.focus(); };
  });
</script>

{#if open}
  <div class="backdrop" role="presentation" onclick={(event) => event.currentTarget === event.target && close()} onkeydown={handleKeydown}>
    <dialog open bind:this={dialogElement} class:wide aria-modal="true" aria-labelledby="dialog-title">
      <header class="modal-head">
        <h2 id="dialog-title">{title}</h2>
        <button class="btn icon ghost" type="button" aria-label="Close dialog" onclick={close}><Icon name="close" /></button>
      </header>
      <div class="modal-body">{@render children()}</div>
      {#if footer}
        <footer class="modal-foot">{@render footer()}</footer>
      {/if}
    </dialog>
  </div>
{/if}

<style>
  .backdrop { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 18px; background: rgb(18 20 18 / 38%); backdrop-filter: blur(2px); }
  dialog { width: min(640px, 96vw); max-height: min(800px, 92vh); display: grid; grid-template-rows: auto minmax(0, 1fr) auto; overflow: hidden; border: 1px solid var(--rule); border-radius: var(--radius-md); background: var(--surface-raised); color: var(--ink); box-shadow: var(--shadow-float); }
  dialog.wide { width: min(980px, 96vw); }
  .modal-head, .modal-foot { display: flex; align-items: center; gap: 8px; padding: 12px 14px; border-bottom: 1px solid var(--rule); }
  .modal-head h2 { margin: 0; font-size: 1rem; }
  .modal-head .btn { margin-left: auto; }
  .modal-body { overflow: auto; padding: 15px; }
  .modal-foot { justify-content: flex-end; border-top: 1px solid var(--rule); border-bottom: 0; }
  @media (max-width: 660px) {
    .backdrop { align-items: end; padding: 0; }
    dialog, dialog.wide { width: 100vw; max-height: 92vh; border-right: 0; border-bottom: 0; border-left: 0; border-radius: 9px 9px 0 0; }
  }
</style>
