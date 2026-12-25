<script lang="ts">
  import ConfirmDialog from "../lib/ConfirmDialog.svelte";
  import Icon from "../lib/Icon.svelte";
  import { formatNumber, formatSize, t, tn } from "../lib/i18n.svelte";
  import { app, containers, errorMessage, images, panel } from "../lib/ipc";
  import { matches } from "../lib/ports";
  import type { Image, PruneSummary } from "../lib/types";
  import ContainerGroup from "./ContainerGroup.svelte";
  import EngineCard from "./EngineCard.svelte";
  import ImagesSection from "./ImagesSection.svelte";
  import UpdateBanner from "./UpdateBanner.svelte";
  import { store } from "./store.svelte";

  type Dialog =
    | { kind: "quit" }
    | { kind: "stopAll" }
    | { kind: "removeImage"; image: Image }
    | { kind: "prune"; summary: PruneSummary };

  let root: HTMLElement;
  let dialog = $state<Dialog | null>(null);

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

  const groups = $derived(
    store.list.groups
      .map((group) => ({
        group,
        visible: group.containers.filter(
          (c) => (store.filter === "all" || c.running) && matches(c, store.query),
        ),
      }))
      .filter(({ visible }) => visible.length > 0),
  );

  const emptyState = $derived.by(() => {
    if (groups.length > 0) return null;
    if (store.query.trim()) {
      return { title: t("list.noMatchTitle"), text: t("list.noMatchText", { query: store.query.trim() }) };
    }
    if (store.list.total > 0 && store.filter === "running") {
      return { title: t("list.noRunningTitle"), text: t("list.noRunningText") };
    }
    return { title: t("list.emptyTitle"), text: t("list.emptyText") };
  });

  const summary = $derived(
    store.running
      ? t("footer.summary", { running: formatNumber(store.list.running), total: formatNumber(store.list.total) })
      : t("footer.engineOff"),
  );

  function setFilter(filter: "running" | "all") {
    store.filter = filter;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    // With a dialog open, Esc only closes the dialog and the panel stays.
    if (dialog) {
      dialog = null;
      return;
    }
    closePanel();
  }

  function closePanel() {
    panel.hide().catch((error) => console.error("Could not hide the panel:", error));
  }

  async function askPrune() {
    try {
      const summary = await images.prunePreview();
      if (summary.count === 0) store.show({ kind: "info", text: t("confirm.prune.none") });
      else dialog = { kind: "prune", summary };
    } catch (error) {
      store.show({ kind: "error", text: errorMessage(error) });
    }
  }

  async function confirm() {
    const current = dialog;
    dialog = null;
    switch (current?.kind) {
      case "quit":
        await app.quit();
        break;
      case "stopAll":
        await store.run(["\u0000all"], () => containers.stopAll());
        break;
      case "removeImage":
        await store.run([current.image.id], () => images.remove(current.image.id));
        break;
      case "prune":
        await store.run([], async () => {
          const result = await images.prune();
          store.show({
            kind: "info",
            text: t("notice.pruned", { count: formatNumber(result.count), size: formatSize(result.size) }),
          });
        });
        break;
    }
  }

  const dialogText = $derived.by(() => {
    switch (dialog?.kind) {
      case "quit":
        return { title: t("confirm.quit.title"), text: t("confirm.quit.text"), ok: t("confirm.quit.ok") };
      case "stopAll":
        return {
          title: t("confirm.stopAll.title"),
          text: tn("confirm.stopAll.text", store.list.running),
          ok: t("confirm.stopAll.ok"),
        };
      case "removeImage":
        return {
          title: t("confirm.removeImage.title", { name: dialog.image.name ?? "<none>:<none>" }),
          text: t("confirm.removeImage.text", { size: formatSize(dialog.image.size) }),
          ok: t("confirm.removeImage.ok"),
        };
      case "prune":
        return {
          title: t("confirm.prune.title"),
          text: tn(dialog.summary.atLeast ? "confirm.prune.textAtLeast" : "confirm.prune.text", dialog.summary.count, {
            size: formatSize(dialog.summary.size),
          }),
          ok: t("confirm.prune.ok"),
        };
      default:
        return null;
    }
  });
</script>

<!-- A dialog left open when the panel hides should not greet the next opening. -->
<svelte:window onkeydown={onKeydown} onblur={() => (dialog = null)} />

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
    <div class="toolbar">
      <label class="search">
        <Icon name="search" size={14} strokeWidth={2.2} />
        <span class="sr-only">{t("search.placeholder")}</span>
        <input type="search" placeholder={t("search.placeholder")} bind:value={store.query} spellcheck="false" />
      </label>
      <div class="segment" role="group">
        <button class={{ active: store.filter === "running" }} aria-pressed={store.filter === "running"} onclick={() => setFilter("running")}>
          {t("filter.running")}
        </button>
        <button class={{ active: store.filter === "all" }} aria-pressed={store.filter === "all"} onclick={() => setFilter("all")}>
          {t("filter.all")}
        </button>
      </div>
    </div>
  {/if}

  <section class={["list", { detached: !store.running }]}>
    {#if !store.running}
      <div class="empty">
        <span class="empty-icon"><Icon name="power" size={34} strokeWidth={1.6} /></span>
        <span class="empty-title">{t("engine.offTitle")}</span>
        <span class="empty-text">{t("engine.offText")}</span>
      </div>
    {:else}
      {#each groups as { group, visible } (group.project ?? "")}
        <ContainerGroup {group} {visible} />
      {/each}
      {#if emptyState}
        <div class="empty compact">
          <span class="empty-title">{emptyState.title}</span>
          <span class="empty-text">{emptyState.text}</span>
        </div>
      {/if}
      <ImagesSection onremove={(image) => (dialog = { kind: "removeImage", image })} onprune={askPrune} />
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
    {#if store.running && store.list.running > 0}
      <button class="foot-btn amber" onclick={() => (dialog = { kind: "stopAll" })}>{t("footer.stopAll")}</button>
    {/if}
    <button class="foot-btn" onclick={closePanel} title={t("footer.closeHint")}>{t("footer.close")}</button>
    <button class="foot-btn" onclick={() => (dialog = { kind: "quit" })}>{t("footer.quit")}</button>
  </footer>

  {#if dialog && dialogText}
    <ConfirmDialog
      title={dialogText.title}
      text={dialogText.text}
      confirmLabel={dialogText.ok}
      onconfirm={confirm}
      oncancel={() => (dialog = null)}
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
    padding: 10px 12px 8px;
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
    max-height: 600px;
    overflow-y: auto;
    background: var(--surface);
    border-top: 1px solid var(--surface-border);
    border-bottom: 1px solid var(--surface-border);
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
