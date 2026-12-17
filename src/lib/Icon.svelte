<script lang="ts" module>
  // Çizimler tasarım tuvalindeki SVG'lerle aynıdır (24 birimlik ızgara, çizgi ikon).
  const ICONS = {
    cube: ["M12 3 4 7.5v9L12 21l8-4.5v-9L12 3Z", "m4 7.5 8 4.5 8-4.5M12 12v9"],
  } as const;

  export type IconName = keyof typeof ICONS;
</script>

<script lang="ts">
  interface Props {
    name: IconName;
    size?: number;
    strokeWidth?: number;
  }

  let { name, size = 16, strokeWidth = 2 }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#each ICONS[name] as d (d)}
    <path {d} />
  {/each}
</svg>
