<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { engine, errorMessage } from "../lib/ipc";
  import Switch from "../lib/Switch.svelte";
  import { store } from "./store.svelte";

  const status = $derived(store.status);
  const busy = $derived(status.state === "starting" || status.state === "stopping");
  const on = $derived(status.state === "running" || status.state === "starting");

  const subtitle = $derived.by(() => {
    switch (status.state) {
      case "running":
        return [t("engine.running"), status.version && `v${status.version}`, status.socket]
          .filter(Boolean)
          .join(" · ");
      case "starting":
      case "stopping":
        return [t(`engine.${status.state}`), status.provider?.name, t("engine.waiting")]
          .filter(Boolean)
          .join(" · ");
      default:
        return [t("engine.stopped"), status.provider ? t("engine.noAnswer") : t("engine.noProvider")].join(" · ");
    }
  });

  async function toggle(next: boolean) {
    try {
      await engine.toggle(next);
    } catch (error) {
      store.show({ kind: "error", text: errorMessage(error) });
    }
  }
</script>

<div class="card">
  <div class="row">
    <span class="dot {status.state}"></span>
    <div class="text">
      <span class="title">{t("engine.title")}</span>
      <span class="subtitle" title={subtitle}>{subtitle}</span>
    </div>
    <Switch checked={on} {busy} label={t("engine.toggle")} onchange={toggle} />
  </div>
  {#if status.error}
    <p class="error" role="alert">{status.error}</p>
  {/if}
</div>

<style>
  .card {
    margin: 0 12px;
    padding: 12px 14px;
    background: var(--surface);
    border: 1px solid var(--surface-border);
    border-radius: 12px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .dot {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--idle);
  }

  .dot.running {
    background: var(--ok);
  }

  .dot.starting,
  .dot.stopping {
    background: var(--amber);
    animation: blink 1s ease-in-out infinite alternate;
  }

  @keyframes blink {
    to {
      opacity: 0.35;
    }
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .title {
    font-size: 13.5px;
    font-weight: 600;
  }

  .subtitle {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .error {
    margin: 10px 0 0;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--danger-bg);
    color: var(--danger);
    font-size: 12px;
    line-height: 1.4;
    user-select: text;
    -webkit-user-select: text;
  }
</style>
