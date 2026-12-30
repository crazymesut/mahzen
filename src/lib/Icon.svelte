<script lang="ts" module>
  type Shape = { paths?: string[]; rects?: string[]; circles?: string[]; fill?: boolean; cap?: boolean };

  /** Icons from the design canvas, drawn on a 24×24 grid. */
  const ICONS: Record<string, Shape> = {
    cube: { paths: ["M12 3 4 7.5v9L12 21l8-4.5v-9L12 3Z", "m4 7.5 8 4.5 8-4.5M12 12v9"] },
    refresh: { paths: ["M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"], cap: true },
    sliders: { paths: ["M4 7h10M18 7h2M4 17h2M10 17h10"], circles: ["16 7 2", "8 17 2"], cap: true },
    search: { paths: ["m20 20-3.5-3.5"], circles: ["11 11 7"], cap: true },
    chevron: { paths: ["m9 6 6 6-6 6"], cap: true },
    play: { paths: ["M7 4.5v15l13-7.5z"], fill: true },
    stop: { rects: ["4 4 16 16 3"], fill: true },
    logs: { paths: ["M6 3h8l4 4v14H6V3Z", "M9 12h6M9 16h6"], cap: true },
    terminal: { rects: ["3 5 18 14 3"], paths: ["m7 10 3 2-3 2M13 15h4"], cap: true },
    trash: { paths: ["M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"], cap: true },
    external: { paths: ["M14 4h6v6M20 4l-8 8M18 14v5H5V6h5"], cap: true },
    copy: { rects: ["9 9 11 11 2"], paths: ["M5 15V6a2 2 0 0 1 2-2h8"], cap: true },
    power: { paths: ["M12 3v8M6.5 6.5a8 8 0 1 0 11 0"], cap: true },
    close: { paths: ["M6 6l12 12M18 6 6 18"], cap: true },
    check: { paths: ["m5 12.5 4.5 4.5L19 7"], cap: true },
    download: { paths: ["M12 4v11M7 10.5l5 5 5-5M5 20h14"], cap: true },
  };
</script>

<script lang="ts">
  let {
    name,
    size = 16,
    strokeWidth = 2,
    style = "",
  }: { name: keyof typeof ICONS; size?: number; strokeWidth?: number; style?: string } = $props();

  const shape = $derived(ICONS[name]);
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={shape.fill ? "currentColor" : "none"}
  stroke={shape.fill ? "none" : "currentColor"}
  stroke-width={strokeWidth}
  stroke-linecap={shape.cap ? "round" : undefined}
  stroke-linejoin="round"
  aria-hidden="true"
  {style}
>
  {#each shape.paths ?? [] as d (d)}
    <path {d} />
  {/each}
  {#each shape.rects ?? [] as r (r)}
    {const [x, y, w, h, rx] = $derived(r.split(" "))}
    <rect {x} {y} width={w} height={h} {rx} />
  {/each}
  {#each shape.circles ?? [] as c (c)}
    {const [cx, cy, radius] = $derived(c.split(" "))}
    <circle {cx} {cy} r={radius} />
  {/each}
</svg>
