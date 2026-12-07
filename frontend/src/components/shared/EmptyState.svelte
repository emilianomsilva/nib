<script lang="ts">
  interface Props {
    title: string;
    message: string;
    actionLabel?: string;
    onaction?: () => void;
  }
  let { title, message, actionLabel, onaction }: Props = $props();
</script>

<div class="empty-state">
  <div class="seal"><img src="/nib.svg" alt="" /></div>
  <h2>{title}</h2>
  <p>{message}</p>
  {#if actionLabel && onaction}
    <button class="btn primary" type="button" onclick={onaction}>{actionLabel}</button>
  {/if}
</div>

<style>
  .empty-state { height: 100%; display: grid; place-content: center; gap: 8px; padding: 40px; text-align: center; }
  .seal { width: 64px; height: 64px; display: grid; place-items: center; margin: 0 auto 6px; border: 1px solid var(--accent-line); border-radius: 50%; background: var(--surface-raised); overflow: hidden; }
  .seal img { width: 44px; height: 44px; object-fit: contain; }
  h2 { margin: 0; font-size: 1.16rem; }
  p { max-width: 420px; margin: 0 auto 8px; color: var(--ink-soft); font-size: .86rem; }
</style>
