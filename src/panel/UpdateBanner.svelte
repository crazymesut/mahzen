<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n.svelte";
  import { app, errorMessage, RELEASES_URL, updates } from "../lib/ipc";
  import { store } from "./store.svelte";

  let installing = $state(false);

  const update = $derived(store.update);
  const visible = $derived(update !== null && (installing || store.updateDismissed !== update.version));
  const share = $derived.by(() => {
    const progress = store.updateProgress;
    if (!progress?.total) return null;
    return Math.min(1, progress.downloaded / progress.total);
  });
  const status = $derived.by(() => {
    if (!update) return "";
    if (!installing) return t("update.availableText", { current: update.currentVersion });
    if (share === 1) return t("update.restarting");
    if (share === null) return t("update.downloadingUnknown");
    return t("update.downloading", { percent: `${Math.round(share * 100)}%` });
  });

  async function install() {
    if (!update) return;
    if (!update.canInstall) {
      await app.openUrl(RELEASES_URL).catch((error) => store.show({ kind: "error", text: errorMessage(error) }));
      return;
    }
    installing = true;
    try {
      // On success Mahzen restarts and this never returns.
      await updates.install();
    } catch (error) {
      store.show({ kind: "error", text: errorMessage(error) });
    }
    installing = false;
    store.updateProgress = null;
  }
</script>

{#if visible && update}
  <div class="update" role="status">
    <span class="icon"><Icon name="download" size={16} strokeWidth={2.2} /></span>
    <div class="text">
      <span class="title" title={update.notes ?? ""}>{t("update.available", { version: update.version })}</span>
      <span class="status">{status}</span>
      {#if installing}
        <span class="bar"><span class="fill" style="width: {(share ?? 0.05) * 100}%"></span></span>
      {/if}
    </div>
    {#if !installing}
      <button class="later" onclick={() => (store.updateDismissed = update.version)}>{t("update.later")}</button>
      <button class="install" onclick={install}>{update.canInstall ? t("update.install") : t("update.download")}</button>
    {/if}
  </div>
{/if}

<style>
  .update {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 12px 10px;
    padding: 9px 10px 9px 11px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 25%, transparent);
  }

  .icon {
    flex: none;
    width: 28px;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    color: #fff;
    background: var(--accent);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .title {
    font-size: 13px;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status {
    font-size: 11.5px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .bar {
    height: 4px;
    margin-top: 3px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    transition: width 0.2s ease;
  }

  .later {
    flex: none;
    height: 28px;
    padding: 0 6px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
  }

  .install {
    flex: none;
    height: 28px;
    padding: 0 11px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 650;
    color: #fff;
    background: var(--accent);
  }
</style>
