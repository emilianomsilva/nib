<script lang="ts">
  interface Props { size?: number; }
  let { size = 1 }: Props = $props();
</script>

<span class="spinner" style={`font-size:${size}em`} aria-label="Loading" role="status"></span>

<style>
  .spinner {
    display: inline-block;
    width: 1em;
    height: 1em;
    border: 2px solid color-mix(in srgb, currentColor 25%, transparent);
    border-top-color: currentColor;
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }

  @keyframes spin { to { transform: rotate(360deg); } }
</style>
