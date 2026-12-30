<script lang="ts">
  import ConfirmDialog from "../lib/ConfirmDialog.svelte";
  import Icon from "../lib/Icon.svelte";
  import { formatNumber, formatSize, t, tn } from "../lib/i18n.svelte";
  import { app, errorMessage, panel } from "../lib/ipc";
  import { matches } from "../lib/ports";
  import type { Container, Group } from "../lib/types";
  import ContainerGroup from "./ContainerGroup.svelte";
  import {
    askPruneImages,
    askPruneNetworks,
    askPruneVolumes,
    askQuit,
    askRemoveImage,
    askRemoveNetwork,
    askRemoveVolume,
    askStopAll,
  } from "./dialogs";
  import DiskTab from "./DiskTab.svelte";
  import EngineCard from "./EngineCard.svelte";
  import ResourceList, { type Resource } from "./ResourceList.svelte";
  import Tabs from "./Tabs.svelte";
  import UpdateBanner from "./UpdateBanner.svelte";
  import { reclaimable, store } from "./store.svelte";

  let root: HTMLElement;
  /** The panel has the focus. Starts true so the first measurement does not wait for it. */
  let active = $state(true);

  $effect(() => {
    let stop: (() => void) | undefined;
    store
      .start()
      .then((unlisten) => (stop = unlisten))
      .catch((error) => store.show({ kind: "error", text: errorMessage(error) }));
    return () => stop?.();
  });

  // The window is the panel: it follows the content height as it grows and shrinks.
  $effect(() => {
    const observer = new ResizeObserver(([entry]) => {
      const height = Math.ceil(entry.borderBoxSize[0].blockSize);
      panel.resize(height).catch((error) => console.error("Could not resize the panel:", error));
    });
    observer.observe(root);
    return () => observer.disconnect();
  });

  // Measuring the disk is slow, so it is done when someone looks: once to show the
  // total, then again after changes while a tab that shows sizes is open.
  $effect(() => {
    const shown = store.tab === "disk" || store.tab === "volumes" || store.disk === null;
    if (!store.running || !active || !shown || !store.diskStale || store.diskLoading) return;
    const timer = setTimeout(() => store.loadDisk(), store.disk ? 800 : 0);
    return () => clearTimeout(timer);
  });

  type Shown = { key: string; group: Group; visible: Container[]; unused: boolean };

  /** The core's groups, with the unused containers split off into a last one. */
  const groups = $derived.by((): Shown[] => {
    const all = store.list.groups.map((group) => ({
      key: `group:${group.project ?? ""}`,
      group: { ...group, containers: group.containers.filter((c) => !c.unused) },
      unused: false,
    }));
    const unused = store.list.groups.flatMap((group) => group.containers.filter((c) => c.unused));
    all.push({
      key: "unused",
      group: { project: null, legacyCompose: false, containers: unused, running: 0 },
      unused: true,
    });
    return all
      .map((entry) => ({
        ...entry,
        visible: entry.group.containers.filter(
          (c) => (store.filter === "all" || c.running) && matches(c, store.query),
        ),
      }))
      .filter(({ visible }) => visible.length > 0);
  });

  const resources = $derived.by((): Resource[] => {
    switch (store.tab) {
      case "images":
        return store.images.images.map((image) => ({
          ...image,
          name: image.name ?? "<none>:<none>",
          title: image.tags.join(", ") || image.id,
          detail: formatSize(image.size),
          unusedLabel: image.dangling ? t("images.dangling") : t("usage.none"),
          onremove: () => askRemoveImage(image),
        }));
      case "volumes":
        return store.volumes.map((volume) => {
          const size = store.disk?.volumeSizes[volume.name] ?? null;
          return {
            ...volume,
            id: volume.name,
            title: volume.name,
            detail: size === null ? "–" : formatSize(size),
            size,
            unusedLabel: volume.anonymous ? t("volumes.anonymous") : t("usage.none"),
            onremove: () => askRemoveVolume(volume),
          };
        });
      case "networks":
        return store.networks.map((network) => ({
          ...network,
          title: network.name,
          detail: network.subnet ? `${network.driver} · ${network.subnet}` : network.driver,
          size: null,
          unusedLabel: t("usage.none"),
          onremove: () => askRemoveNetwork(network),
        }));
      default:
        return [];
    }
  });

  const found = $derived.by(() => {
    const query = store.query.trim().toLowerCase();
    if (!query) return resources;
    return resources.filter((item) =>
      [item.title, item.name, item.detail, ...item.projects, ...item.usedBy].some((text) =>
        text.toLowerCase().includes(query),
      ),
    );
  });

  const prune = $derived(
    { images: askPruneImages, volumes: askPruneVolumes, networks: askPruneNetworks }[store.tab as string] ?? (() => {}),
  );

  const emptyState = $derived.by(() => {
    if (store.tab === "disk") return null;
    if (store.tab === "containers" ? groups.length > 0 : found.length > 0) return null;
    if (store.query.trim()) {
      return { title: t("list.noMatchTitle"), text: t("list.noMatchText", { query: store.query.trim() }) };
    }
    if (store.tab !== "containers") return { title: t(`${store.tab}.empty`), text: "" };
    if (store.list.total > 0 && store.filter === "running") {
      return { title: t("list.noRunningTitle"), text: t("list.noRunningText") };
    }
    return { title: t("list.emptyTitle"), text: t("list.emptyText") };
  });

  const summary = $derived.by(() => {
    if (!store.running) return t("footer.engineOff");
    const disk = store.disk;
    switch (store.tab) {
      case "images":
        // Layers shared between images take space once; only the measurement knows that.
        return `${tn("images.count", store.images.images.length)} · ${formatSize(disk?.images.size ?? store.images.totalSize)}`;
      case "volumes": {
        const count = tn("volumes.count", store.volumes.length);
        return disk ? `${count} · ${formatSize(disk.volumes.size)}` : count;
      }
      case "networks":
        return tn("networks.count", store.networks.length);
      case "disk":
        return disk ? t("disk.free", { size: formatSize(reclaimable(disk)) }) : "";
      default:
        return t("footer.summary", { running: formatNumber(store.list.running), total: formatNumber(store.list.total) });
    }
  });

  function setFilter(filter: "running" | "all") {
    store.filter = filter;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    // With a dialog open, Esc only closes the dialog and the panel stays.
    if (store.dialog) {
      store.dialog = null;
      return;
    }
    closePanel();
  }

  function closePanel() {
    panel.hide().catch((error) => console.error("Could not hide the panel:", error));
  }

  function onBlur() {
    active = false;
    // A dialog left open when the panel hides should not greet the next opening.
    store.dialog = null;
  }

  async function confirm() {
    const current = store.dialog;
    store.dialog = null;
    await current?.run();
  }
</script>

<svelte:window onkeydown={onKeydown} onblur={onBlur} onfocus={() => (active = true)} />

<main class="panel" bind:this={root}>
  <header class="head">
    <span class="logo"><Icon name="cube" size={22} strokeWidth={1.8} /></span>
    <h1 class="title">Mahzen</h1>
    <button
      class={["head-btn", { spinning: store.refreshing }]}
      aria-label={t("panel.refresh")}
      title={t("panel.refresh")}
      onclick={() => store.refresh()}
    >
      <Icon name="refresh" size={17} />
    </button>
    <button class="head-btn" aria-label={t("panel.settings")} title={t("panel.settings")} onclick={() => app.openSettings()}>
      <Icon name="sliders" size={17} />
    </button>
  </header>

  <UpdateBanner />
  <EngineCard />

  {#if store.running}
    <Tabs />
  {/if}

  {#if store.running && store.tab !== "disk"}
    {const placeholder = $derived(t(`search.${store.tab}`))}
    <div class="toolbar">
      <label class="search">
        <Icon name="search" size={14} strokeWidth={2.2} />
        <span class="sr-only">{placeholder}</span>
        <input type="search" {placeholder} bind:value={store.query} spellcheck="false" />
      </label>
      {#if store.tab === "containers"}
        <div class="segment" role="group">
          <button class={{ active: store.filter === "running" }} aria-pressed={store.filter === "running"} onclick={() => setFilter("running")}>
            {t("filter.running")}
          </button>
          <button class={{ active: store.filter === "all" }} aria-pressed={store.filter === "all"} onclick={() => setFilter("all")}>
            {t("filter.all")}
          </button>
        </div>
      {/if}
    </div>
  {/if}

  <section
    class={["list", { detached: !store.running, flush: store.running && store.tab === "disk" }]}
    id="tab-panel"
    role={store.running ? "tabpanel" : undefined}
    aria-labelledby={store.running ? `tab-${store.tab}` : undefined}
  >
    {#if !store.running}
      <div class="empty">
        <span class="empty-icon"><Icon name="power" size={34} strokeWidth={1.6} /></span>
        <span class="empty-title">{t("engine.offTitle")}</span>
        <span class="empty-text">{t("engine.offText")}</span>
      </div>
    {:else}
      {#if store.tab === "containers"}
        {#each groups as { key, group, visible, unused } (key)}
          <ContainerGroup {group} {visible} {unused} />
        {/each}
      {:else if store.tab === "disk"}
        <DiskTab />
      {:else}
        <ResourceList items={found} countKey="{store.tab}.count" onprune={prune} />
      {/if}
      {#if emptyState}
        <div class="empty compact">
          <span class="empty-title">{emptyState.title}</span>
          {#if emptyState.text}<span class="empty-text">{emptyState.text}</span>{/if}
        </div>
      {/if}
    {/if}
  </section>

  {#if store.notice}
    <div class="notice {store.notice.kind}" role={store.notice.kind === "error" ? "alert" : "status"}>
      <span class="notice-text">{store.notice.text}</span>
      <button class="notice-close" aria-label={t("notice.dismiss")} title={t("notice.dismiss")} onclick={() => (store.notice = null)}>
        <Icon name="close" size={12} strokeWidth={2.4} />
      </button>
    </div>
  {/if}

  <footer class="foot">
    <span class="summary">{summary}</span>
    {#if store.running && store.tab === "containers" && store.list.running > 0}
      <button class="foot-btn amber" onclick={askStopAll}>{t("footer.stopAll")}</button>
    {/if}
    <button class="foot-btn" onclick={closePanel} title={t("footer.closeHint")}>{t("footer.close")}</button>
    <button class="foot-btn" onclick={askQuit}>{t("footer.quit")}</button>
  </footer>

  {#if store.dialog}
    <ConfirmDialog
      title={store.dialog.title}
      text={store.dialog.text}
      confirmLabel={store.dialog.ok}
      onconfirm={confirm}
      oncancel={() => (store.dialog = null)}
    />
  {/if}
</main>

<style>
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    width: 100%;
    overflow: hidden;
    background: var(--panel-bg);
    border: 1px solid var(--panel-border);
    border-radius: var(--panel-radius);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 12px 8px 16px;
  }

  .logo {
    display: flex;
    color: var(--accent);
  }

  .title {
    flex: 1;
    margin: 0;
    font-size: 15px;
    font-weight: 700;
  }

  .head-btn {
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    color: var(--text-muted);
  }

  .spinning :global(svg) {
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
  }

  .search {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 10px;
    border-radius: 8px;
    background: var(--field-bg);
    color: var(--text-muted);
    font-size: 13px;
  }

  .search input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    outline: none;
    color: var(--text);
  }

  .search input::-webkit-search-cancel-button {
    cursor: pointer;
  }

  .search:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .segment {
    flex: none;
    display: flex;
    padding: 2px;
    border-radius: 8px;
    background: var(--field-bg);
  }

  .segment button {
    height: 26px;
    padding: 0 10px;
    border-radius: 6px;
    font-size: 12.5px;
    font-weight: 600;
  }

  .segment button.active,
  .segment button.active:hover {
    background: var(--segment-active);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.18);
  }

  .list {
    /* With the tabs, a notice and the update banner the panel must stay under the
       window limit (MAX_HEIGHT in panel.rs). */
    max-height: 552px;
    overflow-y: auto;
    background: var(--surface);
    border-top: 1px solid var(--surface-border);
    border-bottom: 1px solid var(--surface-border);
  }

  /* The line under the tabs is already there. */
  .list.flush {
    border-top: none;
  }

  .list.detached {
    margin-top: 10px;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 56px 32px;
    text-align: center;
  }

  .empty.compact {
    padding: 28px 32px;
    border-bottom: 1px solid var(--row-border);
  }

  .empty-icon {
    display: flex;
    color: var(--text-faint);
  }

  .empty-title {
    font-size: 14px;
    font-weight: 600;
  }

  .empty-text {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }

  .notice {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin: 8px 12px 0;
    padding: 8px 6px 8px 10px;
    border-radius: 8px;
    font-size: 12px;
    line-height: 1.4;
  }

  .notice.error {
    color: var(--danger);
    background: var(--danger-bg);
  }

  .notice.info {
    color: var(--ok-text);
    background: var(--ok-bg);
  }

  .notice-text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }

  .notice-close {
    flex: none;
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 5px;
    color: inherit;
  }

  .foot {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 8px 10px 10px 16px;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .summary {
    flex: 1;
    min-width: 0;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .foot-btn {
    flex: none;
    height: 28px;
    padding: 0 8px;
    border-radius: 7px;
    font-size: 12.5px;
  }

  .foot-btn.amber {
    color: var(--amber);
    font-weight: 600;
  }
</style>
