<script lang="ts">
  import Switch from "../lib/Switch.svelte";
  import { getLocale, languageName, LOCALES, t } from "../lib/i18n.svelte";
  import { app, engine, errorMessage, events, RELEASES_URL, settings as api, setWindowTitle, updates } from "../lib/ipc";
  import { localeFromTag } from "../lib/i18n.svelte";
  import type { AppInfo, EngineStatus, ProviderInfo, Settings, SettingsView, UpdateInfo } from "../lib/types";
  import { display, fromEvent } from "./shortcut";

  let view = $state<SettingsView | null>(null);
  let info = $state<AppInfo | null>(null);
  let status = $state<EngineStatus | null>(null);
  let error = $state<string | null>(null);
  let saved = $state(false);
  let recording = $state(false);
  let savedTimer: ReturnType<typeof setTimeout> | undefined;
  /** `undefined` until a check ran; `null` means up to date. */
  let update = $state<UpdateInfo | null | undefined>(undefined);
  let checking = $state(false);
  let installing = $state(false);

  const updateText = $derived.by(() => {
    if (!info) return "";
    if (installing) return t("update.restarting");
    if (update) return t("settings.updateReady", { version: update.version });
    if (update === null) return t("settings.upToDate", { version: info.version });
    return t("settings.currentVersion", { version: info.version });
  });

  const mac = $derived(info?.platform !== "windows" && info?.platform !== "linux");
  const osName = $derived(
    info?.platform === "windows" ? "Windows" : info?.platform === "linux" ? "Linux" : "macOS",
  );
  const systemLanguage = $derived(languageName(localeFromTag(navigator.language)));

  /** The provider whose commands are edited: the chosen one, else the automatic pick. */
  const editing = $derived.by((): ProviderInfo | null => {
    if (!view) return null;
    const id = view.settings.provider ?? status?.provider?.id ?? view.providers[0]?.id;
    return view.providers.find((p) => p.id === id) ?? null;
  });

  async function load() {
    const [nextView, nextInfo, nextStatus] = await Promise.all([api.get(), app.info(), engine.status()]);
    view = nextView;
    info = nextInfo;
    status = nextStatus;
    update = (await updates.status()) ?? undefined;
  }

  async function checkNow() {
    checking = true;
    try {
      update = await updates.check();
      error = null;
    } catch (e) {
      error = errorMessage(e);
    }
    checking = false;
  }

  async function installUpdate() {
    if (!update) return;
    try {
      if (!update.canInstall) {
        await app.openUrl(RELEASES_URL);
        return;
      }
      installing = true;
      // On success Mahzen restarts and this never returns.
      await updates.install();
    } catch (e) {
      error = errorMessage(e);
    }
    installing = false;
  }

  $effect(() => {
    load().catch((e) => (error = errorMessage(e)));
    let stop: (() => void) | undefined;
    // Provider tags follow the engine; refresh them without touching the inputs.
    events
      .engineStatus(async (next) => {
        status = next;
        const fresh = await api.get();
        if (view) {
          view.providers = fresh.providers;
          view.connectedHost = fresh.connectedHost;
        }
      })
      .then((unlisten) => (stop = unlisten));
    return () => stop?.();
  });

  $effect(() => {
    void getLocale();
    void setWindowTitle(t("settings.windowTitle"));
  });

  async function save(patch: Partial<Settings>) {
    if (!view) return;
    const next = { ...view.settings, ...patch };
    view.settings = next;
    try {
      const stored = await api.save(next);
      error = null;
      const fresh = await api.get();
      view = { ...fresh, settings: stored };
      saved = true;
      clearTimeout(savedTimer);
      savedTimer = setTimeout(() => (saved = false), 1500);
    } catch (e) {
      error = errorMessage(e);
    }
  }

  function pickProvider(id: string) {
    if (!view) return;
    save({ provider: view.settings.provider === id ? null : id });
  }

  function setCommand(provider: ProviderInfo, field: "start" | "stop", value: string) {
    if (!view) return;
    const defaults = field === "start" ? provider.defaultStart : provider.defaultStop;
    const trimmed = value.trim();
    const current = { ...(view.settings.commands[provider.id] ?? {}) };
    current[field] = trimmed === "" || trimmed === defaults ? null : trimmed;
    const commands = { ...view.settings.commands, [provider.id]: current };
    save({ commands });
  }

  function onShortcutKey(event: KeyboardEvent) {
    if (!recording) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") {
      recording = false;
      return;
    }
    if (event.key === "Backspace" || event.key === "Delete") {
      recording = false;
      save({ shortcut: "" });
      return;
    }
    const accelerator = fromEvent(event, mac);
    if (accelerator) {
      recording = false;
      save({ shortcut: accelerator });
    }
  }

  function providerTag(provider: ProviderInfo): { text: string; tone: "ok" | "muted" | "chosen" } {
    if (view?.connectedHost === provider.host) return { text: t("provider.running"), tone: "ok" };
    if (view?.settings.provider === provider.id) return { text: t("provider.chosen"), tone: "chosen" };
    if (provider.installed) return { text: t("provider.found"), tone: "muted" };
    return { text: t("provider.missing"), tone: "muted" };
  }
</script>

<div class="window" lang={getLocale()}>
  {#if error}
    <div class="banner" role="alert">{error}</div>
  {/if}
  {#if view}
    {@const s = view.settings}
    <div class="columns">
      <div class="column">
        <section class="card">
          <div class="card-head">
            <h2>{t("settings.general")}</h2>
            {#if saved}<span class="saved" role="status">{t("settings.saved")}</span>{/if}
          </div>
          <div class="setting">
            <div class="setting-text">
              <label for="language">{t("settings.language")}</label>
              <span class="hint">{t("settings.languageHint")}</span>
            </div>
            <select id="language" class="compact" value={s.language} onchange={(e) => save({ language: e.currentTarget.value })}>
              <option value="system">{t("settings.languageSystem", { name: systemLanguage })}</option>
              {#each LOCALES as locale (locale)}
                <option value={locale}>{languageName(locale)}</option>
              {/each}
            </select>
          </div>
          <div class="setting">
            <div class="setting-text">
              <span>{t("settings.launchAtLogin")}</span>
              <span class="hint">{t("settings.launchAtLoginHint")}</span>
            </div>
            <Switch size="medium" checked={s.launchAtLogin} label={t("settings.launchAtLogin")} onchange={(v) => save({ launchAtLogin: v })} />
          </div>
          <div class="setting">
            <div class="setting-text">
              <span>{t("settings.runningCount")}</span>
              <span class="hint">{t("settings.runningCountHint", { count: 4 })}</span>
            </div>
            <Switch size="medium" checked={s.showRunningCount} label={t("settings.runningCount")} onchange={(v) => save({ showRunningCount: v })} />
          </div>
          <div class="setting">
            <div class="setting-text">
              <span>{t("settings.notifyCrash")}</span>
              <span class="hint">{t("settings.notifyCrashHint", { os: osName })}</span>
            </div>
            <Switch size="medium" checked={s.notifyOnCrash} label={t("settings.notifyCrash")} onchange={(v) => save({ notifyOnCrash: v })} />
          </div>
          <div class="setting">
            <div class="setting-text">
              <span>{t("settings.shortcut")}</span>
              <span class="hint">{t("settings.shortcutHint")}</span>
            </div>
            <button
              class="shortcut"
              class:recording
              title={t("settings.shortcutEdit")}
              onclick={() => (recording = !recording)}
              onkeydown={onShortcutKey}
              onblur={() => (recording = false)}
            >
              {recording ? t("settings.shortcutRecord") : s.shortcut ? display(s.shortcut, mac) : t("settings.shortcutNone")}
            </button>
          </div>
        </section>

        <section class="card">
          <h2>{t("settings.terminal")}</h2>
          <div class="field">
            <label for="terminal">{t("settings.terminalApp")}</label>
            <select id="terminal" value={s.terminal} onchange={(e) => save({ terminal: e.currentTarget.value })}>
              {#each view.terminals as terminal (terminal.id)}
                <option value={terminal.id}>{terminal.name}</option>
              {/each}
            </select>
          </div>
          <div class="field">
            <label for="shell">{t("settings.shell")}</label>
            <select id="shell" value={s.shell} onchange={(e) => save({ shell: e.currentTarget.value as Settings["shell"] })}>
              <option value="auto">{t("settings.shellAuto")}</option>
              <option value="sh">sh</option>
              <option value="bash">bash</option>
              <option value="zsh">zsh</option>
            </select>
          </div>
        </section>

        <section class="card">
          <h2>{t("settings.updates")}</h2>
          <div class="setting">
            <div class="setting-text">
              <span>{t("settings.checkUpdates")}</span>
              <span class="hint">{t("settings.checkUpdatesHint")}</span>
            </div>
            <Switch size="medium" checked={s.checkUpdates} label={t("settings.checkUpdates")} onchange={(v) => save({ checkUpdates: v })} />
          </div>
          <div class="setting">
            <span class="update-state" class:ready={update} title={update?.notes ?? ""}>{updateText}</span>
            {#if update}
              <button class="update-btn primary" disabled={installing} onclick={installUpdate}>
                {update.canInstall ? t("update.install") : t("update.download")}
              </button>
            {:else}
              <button class="update-btn" disabled={checking} onclick={checkNow}>
                {checking ? t("settings.checking") : t("settings.checkNow")}
              </button>
            {/if}
          </div>
        </section>
      </div>

      <section class="card column-card">
        <h2>{t("settings.engine")}</h2>
        <p class="note">{t("settings.engineText")}</p>
        <div class="providers">
          {#each view.providers as provider (provider.id)}
            {@const tag = providerTag(provider)}
            <button
              class="provider"
              class:running={tag.tone === "ok"}
              class:chosen={s.provider === provider.id}
              aria-pressed={s.provider === provider.id}
              onclick={() => pickProvider(provider.id)}
            >
              <span class="provider-dot" class:on={tag.tone === "ok"} class:found={provider.installed && tag.tone !== "ok"}></span>
              <span class="provider-text">
                <span class="provider-name">{provider.name}</span>
                <span class="provider-socket mono">{provider.socket}</span>
              </span>
              <span class="provider-tag {tag.tone}">{tag.text}</span>
            </button>
          {/each}
          <div class="provider static" class:running={!!view.dockerHost && view.connectedHost === view.dockerHost}>
            <span class="provider-dot" class:on={!!view.dockerHost && view.connectedHost === view.dockerHost}></span>
            <span class="provider-text">
              <span class="provider-name">DOCKER_HOST</span>
              <span class="provider-socket mono">{view.dockerHost ?? t("provider.notSet")}</span>
            </span>
            <span class="provider-tag muted" class:ok={!!view.dockerHost && view.connectedHost === view.dockerHost}>
              {view.dockerHost
                ? view.connectedHost === view.dockerHost
                  ? t("provider.running")
                  : t("provider.set")
                : t("provider.empty")}
            </span>
          </div>
        </div>
        <p class="note small">{t("settings.providerPick")}</p>

        {#if editing}
          <span class="section-title">{t("settings.commandsFor", { name: editing.name })}</span>
          {#key editing.id}
            <div class="field">
              <label for="cmd-start">{t("settings.start")}</label>
              <input
                id="cmd-start"
                class="mono"
                spellcheck="false"
                value={editing.start}
                placeholder={editing.defaultStart}
                onchange={(e) => setCommand(editing, "start", e.currentTarget.value)}
              />
            </div>
            <div class="field">
              <label for="cmd-stop">{t("settings.stop")}</label>
              <input
                id="cmd-stop"
                class="mono"
                spellcheck="false"
                value={editing.stop}
                placeholder={editing.defaultStop}
                onchange={(e) => setCommand(editing, "stop", e.currentTarget.value)}
              />
            </div>
          {/key}
          <p class="note">{t("settings.commandsNote")}</p>
        {/if}
      </section>
    </div>
  {/if}
</div>

<style>
  :global(html[data-view="settings"]),
  :global(html[data-view="settings"] body) {
    background: var(--panel-bg);
    height: 100%;
  }

  :global(html[data-view="settings"] body) {
    overflow: auto;
  }

  .window {
    box-sizing: border-box;
    min-height: 100vh;
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .banner {
    padding: 9px 12px;
    border-radius: 8px;
    background: var(--danger-bg);
    color: var(--danger);
    font-size: 12.5px;
    line-height: 1.4;
    user-select: text;
    -webkit-user-select: text;
  }

  .columns {
    display: flex;
    gap: 16px;
    align-items: flex-start;
  }

  .column {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .card {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
    background: var(--surface);
    border: 1px solid var(--surface-border);
    border-radius: 12px;
  }

  .column-card {
    flex: 1;
    min-width: 0;
  }

  .card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2 {
    margin: 0;
    font-size: 13px;
    font-weight: 700;
  }

  .saved {
    font-size: 12px;
    color: var(--ok-text);
  }

  .setting {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .setting-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
  }

  .hint {
    font-size: 12px;
    color: var(--text-muted);
  }

  .update-state {
    flex: 1;
    font-size: 12.5px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .update-state.ready {
    font-weight: 650;
    color: var(--accent);
  }

  .update-btn {
    flex: none;
    height: 28px;
    padding: 0 12px;
    border-radius: 7px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text);
    background: var(--pill-bg);
    border: 1px solid var(--surface-border);
  }

  .update-btn.primary {
    color: #fff;
    background: var(--accent);
    border-color: transparent;
  }

  .update-btn:disabled {
    opacity: 0.6;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field label {
    font-size: 12px;
    color: var(--text-muted);
  }

  select,
  input {
    height: 32px;
    box-sizing: border-box;
    border: 1px solid var(--button-border);
    border-radius: 8px;
    background: var(--surface);
    padding: 0 8px;
    font-size: 13px;
    color: var(--text);
  }

  input {
    padding: 0 10px;
    font-size: 12.5px;
  }

  input.mono {
    font-family: var(--font-mono);
  }

  select.compact {
    flex: none;
    max-width: 170px;
  }

  .shortcut {
    flex: none;
    padding: 4px 10px;
    border-radius: 7px;
    background: var(--shortcut-bg);
    border: 1px solid var(--shortcut-border);
    font-size: 12.5px;
    font-weight: 600;
  }

  .shortcut.recording {
    border-color: var(--accent);
    color: var(--accent);
  }

  .note {
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-muted);
  }

  .note.small {
    font-size: 11.5px;
    margin-top: -4px;
  }

  .providers {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--surface-border);
    border-radius: 10px;
    overflow: hidden;
  }

  .provider {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    border-bottom: 1px solid var(--row-border);
    background: var(--surface);
    text-align: left;
  }

  .provider:last-child {
    border-bottom: none;
  }

  .provider.running {
    background: var(--ok-row);
  }

  .provider.chosen {
    box-shadow: inset 3px 0 0 var(--accent);
  }

  .provider-dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--switch-off);
  }

  .provider-dot.found {
    background: var(--idle);
  }

  .provider-dot.on {
    background: var(--ok);
  }

  .provider-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .provider-name {
    font-size: 13px;
    font-weight: 600;
  }

  .provider-socket {
    font-size: 11.5px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .provider-tag {
    flex: none;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
  }

  .provider-tag.ok {
    color: var(--ok-text);
  }

  .provider-tag.chosen {
    color: var(--accent);
  }

  .section-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-muted);
    letter-spacing: 0.04em;
  }
</style>
