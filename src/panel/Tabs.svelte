<script lang="ts">
  import { formatNumber, formatSize, t } from "../lib/i18n.svelte";
  import { diskTotal, store, TABS, type Tab } from "./store.svelte";

  const figures = $derived<Record<Tab, string>>({
    containers: formatNumber(store.list.total),
    images: formatNumber(store.images.images.length),
    volumes: formatNumber(store.volumes.length),
    networks: formatNumber(store.networks.length),
    disk: store.disk ? formatSize(diskTotal(store.disk)) : "–",
  });

  function onKeydown(event: KeyboardEvent) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = TABS[(TABS.indexOf(store.tab) + step + TABS.length) % TABS.length];
    store.openTab(next);
    document.getElementById(`tab-${next}`)?.focus();
  }
</script>

<div class="tabs" role="tablist" aria-label={t("tab.label")}>
  {#each TABS as tab (tab)}
    <button
      id="tab-{tab}"
      role="tab"
      aria-selected={store.tab === tab}
      aria-controls="tab-panel"
      tabindex={store.tab === tab ? 0 : -1}
      onclick={() => store.openTab(tab)}
      onkeydown={onKeydown}
    >
      <span class="label">{t(`tab.${tab}`)}</span>
      <span class="figure">{figures[tab]}</span>
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    justify-content: space-between;
    margin-top: 6px;
    padding: 0 10px;
    border-bottom: 1px solid var(--surface-border);
  }

  .tabs button {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1px;
    height: 46px;
    padding: 2px 6px 0;
    margin-bottom: -1px;
    border-bottom: 2px solid transparent;
    border-radius: 6px 6px 0 0;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .tabs button[aria-selected="true"] {
    color: var(--accent);
    border-bottom-color: var(--accent);
  }

  .tabs button:focus-visible {
    outline-offset: -2px;
  }

  .label {
    font-size: 12.5px;
    font-weight: 600;
  }

  .figure {
    font-size: 11.5px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }
</style>
