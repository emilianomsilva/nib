<script lang="ts">
  import { iconMarkup, type IconName } from '$src/lib/icons';

  interface Props {
    name: IconName;
    size?: number;
    label?: string;
  }

  let { name, size = 16, label }: Props = $props();
</script>

<svg
  viewBox="0 0 24 24"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-width="1.6"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden={label ? undefined : 'true'}
  aria-label={label}
>
  {@html iconMarkup(name)}
</svg>
