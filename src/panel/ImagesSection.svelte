<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { formatNumber, formatSize, t, tn } from "../lib/i18n.svelte";
  import type { Image } from "../lib/types";
  import { store } from "./store.svelte";

  let {
    onremove,
    onprune,
  }: { onremove: (image: Image) => void; onprune: () => void } = $props();

  const list = $derived(store.images);
  const query = $derived(store.query.trim().toLowerCase());
  const shown = $derived(
    query
      ? list.images.filter((image) => (image.name ?? "").toLowerCase().includes(query))
      : list.images,
  );

  function usage(image: Image): { text: string; used: boolean } {
    if (image.usedBy.length === 1) return { text: image.usedBy[0], used: true };
    if (image.usedBy.length > 1) return { text: t("images.usedByMany", { count: formatNumber(image.usedBy.length) }), used: true };
    return { text: image.dangling ? t("images.dangling") : t("images.unused"), used: false };
  }

  function toggle() {
    store.imagesOpen = !store.imagesOpen;
    store.persist();
  }
</script>

<div>
  <div class="head">
    <button class="toggle" aria-label={t("images.toggle")} aria-expanded={store.imagesOpen} onclick={toggle}>
      <Icon name="chevron" size={14} strokeWidth={2.6} style="transform: rotate({store.imagesOpen ? 90 : 0}deg)" />
    </button>
    <span class="title">{t("images.title")}</span>
    <span class="pill">{tn("images.summary", list.images.length, { size: formatSize(list.totalSize) })}</span>
    <span class="spacer"></span>
    <button class="prune" disabled={list.unused === 0} onclick={onprune}>{t("images.prune")}</button>
  </div>
  {#if store.imagesOpen}
    {#each shown as image (image.id)}
      {@const use = usage(image)}
      <div class="row">
        <div class="info">
          <span class="name" title={image.tags.join(", ") || image.id}>{image.name ?? "<none>:<none>"}</span>
          <span class="meta">
            <span class="size">{formatSize(image.size)}</span>
            <span class="badge" class:used={use.used} title={image.usedBy.join(", ")}>{use.text}</span>
          </span>
        </div>
        <button class="remove" aria-label={t("images.remove")} title={t("images.remove")} onclick={() => onremove(image)}>
          <Icon name="trash" size={15} strokeWidth={1.9} />
        </button>
      </div>
    {:else}
      <div class="empty">{t("images.empty")}</div>
    {/each}
  {/if}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 7px 10px 7px 8px;
    background: var(--group-bg);
    border-top: 1px solid var(--surface-border);
    border-bottom: 1px solid var(--surface-border);
    margin-top: -1px;
  }

  .toggle {
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    color: var(--text-muted);
  }

  .title {
    font-size: 13px;
    font-weight: 700;
  }

  .pill {
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 11.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--pill-text);
    background: var(--pill-bg);
    white-space: nowrap;
  }

  .spacer {
    flex: 1;
  }

  .prune {
    height: 28px;
    padding: 0 9px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    color: var(--amber);
    white-space: nowrap;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px 7px 16px;
    border-bottom: 1px solid var(--row-border);
  }

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .name {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .meta {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .size {
    flex: none;
    font-size: 12px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .badge {
    min-width: 0;
    padding: 0 6px;
    border-radius: 5px;
    font-size: 11px;
    font-weight: 600;
    color: var(--amber-text);
    background: var(--amber-bg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .badge.used {
    color: var(--ok-text);
    background: var(--ok-bg);
  }

  .remove {
    flex: none;
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    color: var(--danger);
  }

  .empty {
    padding: 12px 16px;
    font-size: 12px;
    color: var(--text-faint);
  }
</style>
