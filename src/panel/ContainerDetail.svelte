<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { formatDuration, formatMemory, formatPercent, t } from "../lib/i18n.svelte";
  import { containers, errorMessage, events } from "../lib/ipc";
  import { address, isHttp, published, url } from "../lib/ports";
  import type { Container, Detail, Stats } from "../lib/types";
  import { copy, openExec, openLogs, openUrl, restart, start, stop } from "./actions";
  import { store } from "./store.svelte";

  let { container, onclose }: { container: Container; onclose: () => void } = $props();

  let detail = $state<Detail | null>(null);
  let stats = $state<Stats | null>(null);
  let now = $state(Date.now());

  const busy = $derived(store.busy.includes(container.id));
  const ports = $derived(published(detail?.ports ?? container.ports));
  const shell = $derived(store.shell === "auto" ? "sh" : store.shell);
  const command = $derived(`docker exec -it ${container.name} ${shell}`);

  const subtitle = $derived.by(() => {
    if (!container.running) return `${container.image} · ${t("detail.notRunning")}`;
    const started = detail?.startedAt ? Date.parse(detail.startedAt) : NaN;
    if (Number.isNaN(started)) return container.image;
    return `${container.image} · ${t("detail.runningFor", { duration: formatDuration(now - started) })}`;
  });

  const cpuWidth = $derived(stats ? Math.min(100, stats.cpu) : 0);
  const memoryWidth = $derived(stats && stats.memoryLimit > 0 ? (stats.memoryUsed / stats.memoryLimit) * 100 : 0);

  // Load the details again when the container starts or stops (its ports and IP change).
  $effect(() => {
    void container.running;
    containers
      .detail(container.id)
      .then((value) => (detail = value))
      .catch((error) => store.show({ kind: "error", text: errorMessage(error) }));
  });

  // Stats stream only while this row is open, the container runs and the panel is in view.
  $effect(() => {
    if (!container.running) {
      stats = null;
      return;
    }
    const id = container.id;
    let unlisten: (() => void) | undefined;
    let watching = false;
    const watch = () => {
      if (watching) return;
      watching = true;
      containers.watchStats(id).catch(() => (watching = false));
    };
    const unwatch = () => {
      if (!watching) return;
      watching = false;
      containers.unwatchStats(id).catch(() => {});
    };
    const onVisibility = () => (document.hidden ? unwatch() : watch());
    events.stats((sample) => sample.id === id && (stats = sample)).then((stop) => (unlisten = stop));
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("blur", unwatch);
    window.addEventListener("focus", watch);
    watch();
    return () => {
      unwatch();
      unlisten?.();
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("blur", unwatch);
      window.removeEventListener("focus", watch);
    };
  });

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(timer);
  });
</script>

<div class="detail">
  <button class="head" onclick={onclose} aria-expanded="true" title={t("container.details")}>
    <span class={["dot", { on: container.running }]}></span>
    <span class="head-text">
      <span class="name">{container.name}</span>
      <span class="subtitle">{subtitle}</span>
    </span>
    <span class="chevron"><Icon name="chevron" size={14} strokeWidth={2.6} style="transform: rotate(90deg)" /></span>
  </button>

  <div class="buttons">
    <button class="action" onclick={() => openLogs(container)}>
      <Icon name="logs" size={14} />{t("detail.logs")}
    </button>
    <button
      class="action"
      disabled={!container.running}
      title={container.running ? t("container.exec") : t("detail.execDisabled")}
      onclick={() => openExec(container)}
    >
      <Icon name="terminal" size={14} />{t("detail.exec")}
    </button>
    <button class="action blue" disabled={busy} onclick={() => restart(container)}>
      <Icon name="refresh" size={14} strokeWidth={2.2} />{t("detail.restart")}
    </button>
    {#if container.running}
      <button class="action amber" disabled={busy} onclick={() => stop(container)}>
        <Icon name="stop" size={12} />{t("detail.stop")}
      </button>
    {:else}
      <button class="action green" disabled={busy} onclick={() => start(container)}>
        <Icon name="play" size={12} />{t("detail.start")}
      </button>
    {/if}
  </div>

  <div class="command mono">
    <span class="prompt">$</span>
    <span class="command-text">{command}</span>
    <button class="command-copy" aria-label={t("detail.copyCommand")} title={t("detail.copyCommand")} onclick={() => copy(command)}>
      <Icon name="copy" size={13} />
    </button>
  </div>

  <div class="section">
    <span class="section-title">{t("detail.ports")}</span>
    {#each ports as port (`${port.public}/${port.protocol}`)}
      <div class="address">
        <span class="mapping mono">{port.public} → {port.private}/{port.protocol}</span>
        {#if isHttp(port)}
          <span class="target link">{address(port)}</span>
          <button class="mini blue" aria-label={t("container.openInBrowser")} title={t("container.openInBrowser")} onclick={() => openUrl(url(port))}>
            <Icon name="external" size={14} />
          </button>
        {:else}
          <span class="target">{address(port)} · {port.protocol}</span>
        {/if}
        <button class="mini" aria-label={t("detail.copyAddress")} title={t("detail.copyAddress")} onclick={() => copy(address(port))}>
          <Icon name="copy" size={14} />
        </button>
      </div>
    {/each}
    {#each detail?.domains ?? [] as domain (domain)}
      <div class="address">
        <span class="mapping label">{t("detail.traefik")}</span>
        <span class="target link">{domain}</span>
        <button class="mini blue" aria-label={t("container.openInBrowser")} title={t("container.openInBrowser")} onclick={() => openUrl(domain)}>
          <Icon name="external" size={14} />
        </button>
      </div>
    {/each}
    {#if ports.length === 0 && (detail?.domains.length ?? 0) === 0}
      <span class="none">{t("detail.noPorts")}</span>
    {/if}
  </div>

  {#if container.running}
    <div class="meters">
      <div class="meter">
        <span class="meter-label">{t("detail.cpu")} <b>{stats ? formatPercent(stats.cpu) : "–"}</b></span>
        <span class="track"><span class="fill" style="width: {cpuWidth}%"></span></span>
      </div>
      <div class="meter">
        <span class="meter-label">
          {t("detail.memory")}
          <b>{stats ? `${formatMemory(stats.memoryUsed)} / ${formatMemory(stats.memoryLimit)}` : "–"}</b>
        </span>
        <span class="track"><span class="fill" style="width: {memoryWidth}%"></span></span>
      </div>
    </div>
  {/if}

  {#if detail && (detail.networks.length > 0 || detail.composeFile)}
    <div class="facts">
      {#each detail.networks as network (network.name)}
        <span>
          {t("detail.network")}:
          <span class="fact mono">{network.ip ? `${network.name} · ${network.ip}` : network.name}</span>
        </span>
      {/each}
      {#if detail.composeFile}
        <span>{t("detail.compose")}: <span class="fact mono">{detail.composeFile}</span></span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .detail {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 10px 12px 12px 16px;
    background: var(--detail-bg);
    border-bottom: 1px solid var(--detail-border);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: -4px -6px -4px -6px;
    padding: 4px 6px;
    border-radius: 8px;
    text-align: left;
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--idle);
  }

  .dot.on {
    background: var(--ok);
  }

  .head-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .name {
    font-size: 14px;
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .subtitle {
    font-size: 12px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chevron {
    display: flex;
    color: var(--text-muted);
  }

  .buttons {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
  }

  .action {
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    border: 1px solid var(--button-border);
    border-radius: 8px;
    background: var(--surface);
    font-size: 12.5px;
    font-weight: 600;
  }

  .action.blue {
    color: var(--accent);
  }

  .action.amber {
    color: var(--amber);
  }

  .action.green {
    color: var(--ok-text);
  }

  .command {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 6px 0 10px;
    border-radius: 8px;
    background: var(--code-bg);
    color: var(--code-text);
    font-size: 12px;
  }

  .prompt {
    color: var(--code-muted);
  }

  .command-text {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    user-select: text;
    -webkit-user-select: text;
  }

  .command-copy {
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    color: var(--code-icon);
  }

  .command-copy:hover:not(:disabled) {
    background-color: rgba(255, 255, 255, 0.1);
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .section-title {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-muted);
    letter-spacing: 0.04em;
  }

  .address {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 26px;
    padding: 6px 6px 6px 10px;
    background: var(--surface);
    border: 1px solid var(--surface-border);
    border-radius: 8px;
  }

  .mapping {
    flex: none;
    min-width: 98px;
    font-size: 12px;
    white-space: nowrap;
  }

  .mapping.label {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .target {
    flex: 1;
    min-width: 0;
    font-size: 12.5px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
    -webkit-user-select: text;
  }

  .target.link {
    color: var(--accent);
    font-weight: 600;
  }

  .mini {
    flex: none;
    width: 26px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    color: var(--text-muted);
  }

  .mini.blue {
    color: var(--accent);
  }

  .none {
    font-size: 12px;
    color: var(--text-faint);
  }

  .meters {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }

  .meter {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .meter-label {
    font-size: 12px;
    color: var(--text-muted);
  }

  .meter-label b {
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .track {
    display: block;
    height: 6px;
    border-radius: 3px;
    background: var(--track);
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 6px;
    border-radius: 3px;
    background: var(--accent);
    transition: width 0.4s;
  }

  .facts {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
    color: var(--text-muted);
  }

  .fact {
    color: var(--text);
    user-select: text;
    -webkit-user-select: text;
  }
</style>
