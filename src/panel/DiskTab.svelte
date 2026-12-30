<script lang="ts">
  import { formatSize, t, tn } from "../lib/i18n.svelte";
  import type { DiskShare } from "../lib/types";
  import {
    askPruneBuildCache,
    askPruneContainers,
    askPruneImages,
    askPruneVolumes,
    askSafeClean,
    safeSize,
  } from "./dialogs";
  import { diskTotal, reclaimable, store } from "./store.svelte";

  type Row = { key: string; name: string; count: string; share: DiskShare; note: string; clean: () => void };

  const usage = $derived(store.disk);
  const rows = $derived.by((): Row[] => {
    if (!usage) return [];
    const note = (share: DiskShare, key = "disk.reclaimable") => tn(key, share.unused, { size: formatSize(share.reclaimable) });
    return [
      {
        key: "images",
        name: t("tab.images"),
        count: tn("images.count", usage.images.count),
        share: usage.images,
        note: note(usage.images),
        clean: askPruneImages,
      },
      {
        key: "volumes",
        name: t("tab.volumes"),
        count: tn("volumes.count", usage.volumes.count),
        share: usage.volumes,
        note: note(usage.volumes, "disk.reclaimableVolumes"),
        clean: askPruneVolumes,
      },
      {
        key: "containers",
        name: t("tab.containers"),
        count: tn("containers.count", usage.containers.count),
        share: usage.containers,
        note: note(usage.containers),
        clean: () => askPruneContainers(usage.containers.unused),
      },
      {
        key: "buildCache",
        name: t("disk.buildCache"),
        count: tn("disk.records", usage.buildCache.count),
        share: usage.buildCache,
        note: note(usage.buildCache),
        clean: () => askPruneBuildCache(usage.buildCache.reclaimable),
      },
    ];
  });
  /** Every bar is drawn on the scale of the largest row. */
  const scale = $derived(Math.max(1, ...rows.map((row) => row.share.size)));

  const used = (share: DiskShare) => Math.max(0, share.size - share.reclaimable);
  const width = (bytes: number) => `${(bytes / scale) * 100}%`;
</script>

{#if usage}
  <div class="top">
    <div class="headline">
      <div class="figure">
        <span class="total">{formatSize(diskTotal(usage))}</span>
        <span class="caption">{t("disk.caption")}</span>
      </div>
      {#if safeSize(usage) > 0}
        <button class="safe" title={t("disk.safeHint")} onclick={() => askSafeClean(usage)}>
          {t("disk.safeClean", { size: formatSize(safeSize(usage)) })}
        </button>
      {/if}
    </div>
    <div class="legend">
      <span><i class="used"></i>{t("disk.used", { size: formatSize(diskTotal(usage) - reclaimable(usage)) })}</span>
      <span><i class="free"></i>{t("disk.free", { size: formatSize(reclaimable(usage)) })}</span>
    </div>
  </div>
  {#each rows as row (row.key)}
    <div class="row">
      <div class="line">
        <span class="name">{row.name}</span>
        <span class="count">{row.count}</span>
        <span class="size">{formatSize(row.share.size)}</span>
      </div>
      <!-- The numbers are in the text around it. -->
      <div class="bar" aria-hidden="true" title={`${t("disk.used", { size: formatSize(used(row.share)) })} · ${row.note}`}>
        {#if used(row.share) > 0}<i class="used" style="width: {width(used(row.share))}"></i>{/if}
        {#if row.share.reclaimable > 0}<i class="free" style="width: {width(row.share.reclaimable)}"></i>{/if}
      </div>
      <div class="line foot">
        <span class="note">{row.share.unused > 0 ? row.note : t("disk.nothing")}</span>
        {#if row.share.unused > 0}
          <button class="clean" aria-label={t("disk.cleanNamed", { name: row.name })} onclick={row.clean}>
            {t("group.clean")}
          </button>
        {/if}
      </div>
    </div>
  {/each}
{:else}
  <div class="empty" role="status">
    {store.diskError ?? t("disk.measuring")}
  </div>
{/if}

<style>
  .top {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
    background: var(--group-bg);
    border-bottom: 1px solid var(--surface-border);
  }

  .headline {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .figure {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .total {
    font-size: 22px;
    font-weight: 700;
    line-height: 1.2;
  }

  .caption,
  .legend,
  .count,
  .note {
    font-size: 12px;
    color: var(--text-muted);
  }

  .safe {
    flex: none;
    height: 32px;
    padding: 0 12px;
    border-radius: 8px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--amber-text);
    background: var(--amber-bg);
  }

  .safe:hover:not(:disabled) {
    background: var(--amber-bg);
    filter: brightness(0.95);
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
  }

  .legend span {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .legend i {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }

  i.used {
    background: var(--bar-used);
  }

  i.free {
    background: var(--bar-free);
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 10px 8px 16px;
    border-bottom: 1px solid var(--row-border);
  }

  .line {
    display: flex;
    align-items: baseline;
    gap: 6px;
    padding-right: 6px;
  }

  .line.foot {
    align-items: center;
    min-height: 28px;
    padding-right: 0;
  }

  .name {
    font-size: 13.5px;
    font-weight: 600;
  }

  .count,
  .note {
    flex: 1;
    min-width: 0;
  }

  .size {
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .bar {
    display: flex;
    gap: 2px;
    height: 8px;
    margin-right: 6px;
  }

  .bar i {
    min-width: 3px;
  }

  .bar i:last-child {
    border-radius: 0 4px 4px 0;
  }

  .clean {
    flex: none;
    height: 28px;
    padding: 0 8px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    color: var(--amber);
  }

  .empty {
    padding: 56px 32px;
    text-align: center;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
</style>
