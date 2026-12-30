<script lang="ts">
  import { tick } from "svelte";
  import Switch from "../lib/Switch.svelte";
  import { getLocale, t } from "../lib/i18n.svelte";
  import { app, errorMessage, events, logs, setWindowTitle } from "../lib/ipc";
  import type { Level, LogLine, LogSession } from "../lib/types";

  /** Lines kept in memory; older ones drop off the top. */
  const MAX_LINES = 20_000;
  /** Lines per virtual block; only blocks near the viewport are in the DOM. */
  const BLOCK = 100;
  const ROW_ESTIMATE = 20;
  const COLORS = ["#6cb2ff", "#5ad1b0", "#c39bff", "#ff9fd0", "#8fd16a", "#ffb380", "#7fd8e8", "#e6d36a"];
  const LEVEL_LABEL: Record<Level, string> = { info: "INFO", warn: "WARN", error: "ERROR" };

  type Row = LogLine & { id: number; order: string };

  let session = $state<LogSession | null>(null);
  let error = $state<string | null>(null);
  let lines = $state.raw<Row[]>([]);
  let nextId = 0;

  let tab = $state<number | "all">("all");
  let query = $state("");
  let level = $state<"all" | "warn" | "error">("all");
  let timestamps = $state(true);
  let follow = $state(true);
  let flash = $state<string | null>(null);

  let scroller = $state<HTMLElement>();
  let scrollTop = $state(0);
  let viewport = $state(0);
  let heights = $state<Record<number, number>>({});
  let autoScrolling = false;

  const multi = $derived((session?.sources.length ?? 0) > 1);
  const labelWidth = $derived(
    Math.min(16, Math.max(3, ...(session?.sources.map((s) => s.label.length) ?? [3]))),
  );

  const regex = $derived.by(() => {
    if (!query) return null;
    try {
      return new RegExp(query, "i");
    } catch {
      return undefined;
    }
  });

  const filtered = $derived(
    lines.filter(
      (line) =>
        (tab === "all" || line.source === tab) &&
        (level === "all" || line.level === "error" || (level === "warn" && line.level === "warn")) &&
        (!regex || regex.test(line.text)),
    ),
  );

  const blocks = $derived.by(() => {
    const result: { key: number; rows: Row[]; top: number; height: number }[] = [];
    let top = 0;
    for (let i = 0; i < filtered.length; i += BLOCK) {
      const rows = filtered.slice(i, i + BLOCK);
      const key = rows[0].id;
      const height = heights[key] ?? rows.length * ROW_ESTIMATE;
      result.push({ key, rows, top, height });
      top += height;
    }
    return result;
  });

  const totalHeight = $derived(blocks.reduce((sum, b) => sum + b.height, 0));
  const shown = $derived(
    blocks.filter((b) => b.top + b.height >= scrollTop - viewport && b.top <= scrollTop + 2 * viewport),
  );
  const padTop = $derived(shown[0]?.top ?? 0);
  const padBottom = $derived(
    shown.length ? totalHeight - (shown[shown.length - 1].top + shown[shown.length - 1].height) : 0,
  );

  $effect(() => {
    let unlisten: (() => void) | undefined;
    // Listen before subscribing so the first batch is not missed.
    events
      .logLines((batch) => {
        let previous = lines.length ? lines[lines.length - 1].order : "";
        let ordered = true;
        const rows = batch.map((line) => {
          const order = line.time ? sortKey(line.time) : previous;
          if (order < previous) ordered = false;
          previous = order;
          return { ...line, id: nextId++, order };
        });
        const all = lines.concat(rows);
        // Containers send their backlogs one after another; keep one timeline.
        if (!ordered) all.sort((a, b) => (a.order < b.order ? -1 : a.order > b.order ? 1 : a.id - b.id));
        lines = all.length > MAX_LINES ? all.slice(all.length - MAX_LINES) : all;
      })
      .then(async (stop) => {
        unlisten = stop;
        const value = await logs.subscribe();
        session = value;
        const focus = value.sources.findIndex((s) => s.id === value.focus);
        tab = value.sources.length > 1 && focus >= 0 ? focus : "all";
      })
      .catch((e) => (error = errorMessage(e)));
    return () => unlisten?.();
  });

  $effect(() => {
    if (session) void setWindowTitle(t("logs.windowTitle", { name: session.title }));
  });

  // Keep the newest line in view while following.
  $effect(() => {
    void filtered;
    void totalHeight;
    if (!follow || !scroller) return;
    tick().then(() => {
      if (!scroller) return;
      autoScrolling = true;
      scroller.scrollTop = scroller.scrollHeight;
    });
  });

  function onScroll() {
    if (!scroller) return;
    scrollTop = scroller.scrollTop;
    if (autoScrolling) {
      autoScrolling = false;
      return;
    }
    const atBottom = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 24;
    follow = atBottom;
  }

  /** Docker trims trailing zeros of the nanoseconds; pad them so times sort as text. */
  function sortKey(time: string): string {
    return time.replace(/(\d{2}:\d{2}:\d{2})(?:\.(\d+))?/, (_, hms: string, fraction = "") => `${hms}.${fraction.padEnd(9, "0")}`);
  }

  function color(source: number): string {
    return COLORS[source % COLORS.length];
  }

  /** Docker's RFC 3339 time (nanoseconds) as local HH:MM:SS.mmm. */
  function clock(time: string | null): string {
    if (!time) return "";
    const trimmed = time.replace(/(\.\d{3})\d*/, "$1");
    const date = new Date(trimmed);
    if (Number.isNaN(date.getTime())) return time;
    const pad = (n: number, w = 2) => String(n).padStart(w, "0");
    return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}.${pad(date.getMilliseconds(), 3)}`;
  }

  function visibleText(): string {
    return filtered
      .map((line) =>
        [
          timestamps ? clock(line.time) : null,
          multi ? session?.sources[line.source]?.label : null,
          LEVEL_LABEL[line.level],
          line.text,
        ]
          .filter((part) => part !== null)
          .join(" "),
      )
      .join("\n");
  }

  function showFlash(text: string) {
    flash = text;
    setTimeout(() => (flash = null), 1800);
  }

  async function copyAll() {
    try {
      await app.copy(visibleText());
      showFlash(t("logs.copied"));
    } catch (e) {
      error = errorMessage(e);
    }
  }

  async function save() {
    try {
      const saved = await logs.save(`mahzen-${session?.title ?? "logs"}`, visibleText());
      if (saved) showFlash(t("logs.saved"));
    } catch (e) {
      error = errorMessage(e);
    }
  }

  function setFollow(value: boolean) {
    follow = value;
    if (value && scroller) {
      autoScrolling = true;
      scroller.scrollTop = scroller.scrollHeight;
    }
  }
</script>

<div class="window" lang={getLocale()} style="--label-width: {labelWidth}ch">
  <div class="toolbar">
    <div class="tabs-row">
      {#if session}
        {#if multi}
          <button class={["tab", { active: tab === "all" }]} onclick={() => (tab = "all")}>
            {t("logs.all", { name: session.title })}
          </button>
          {#each session.sources as source, index (source.id)}
            <button class={["tab", { active: tab === index }]} title={source.name} onclick={() => (tab = index)}>
              <span class="tab-dot" style="background: {color(index)}"></span>{source.label}
            </button>
          {/each}
        {:else}
          <span class="tab active static">{session.sources[0]?.name}</span>
        {/if}
      {/if}
      <span class="spacer"></span>
      {#if flash}<span class="flash" role="status">{flash}</span>{/if}
      <button class="tool" onclick={() => (lines = [])}>{t("logs.clear")}</button>
      <button class="tool" onclick={copyAll}>{t("logs.copy")}</button>
      <button class="tool" onclick={save}>{t("logs.save")}</button>
    </div>
    <div class="filter-row">
      <label class={["search", { invalid: regex === undefined }]}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true">
          <circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" />
        </svg>
        <span class="sr-only">{t("logs.search")}</span>
        <input placeholder={t("logs.search")} bind:value={query} spellcheck="false" />
        {#if regex === undefined}<span class="invalid-text">{t("logs.badRegex")}</span>{/if}
      </label>
      <div class="levels" role="group">
        <button class={["level", { active: level === "all" }]} aria-pressed={level === "all"} onclick={() => (level = "all")}>
          {t("logs.level.all")}
        </button>
        <button class={["level warn", { active: level === "warn" }]} aria-pressed={level === "warn"} onclick={() => (level = "warn")}>
          {t("logs.level.warn")}
        </button>
        <button class={["level error", { active: level === "error" }]} aria-pressed={level === "error"} onclick={() => (level = "error")}>
          {t("logs.level.error")}
        </button>
      </div>
    </div>
  </div>

  <div class="lines mono" bind:this={scroller} bind:clientHeight={viewport} onscroll={onScroll}>
    {#if error}
      <p class="message error">{error}</p>
    {:else if filtered.length === 0}
      <p class="message">{t("logs.empty")}</p>
    {/if}
    <div style="height: {padTop}px"></div>
    {#each shown as block (block.key)}
      <div bind:clientHeight={heights[block.key]}>
        {#each block.rows as line (line.id)}
          <div class="line {line.level}">
            {#if timestamps}<span class="time">{clock(line.time)}</span>{/if}
            {#if multi}
              <span class="source" style="color: {color(line.source)}">{session?.sources[line.source]?.label}</span>
            {/if}
            <span class="level-tag">{LEVEL_LABEL[line.level]}</span>
            <span class="text">{line.text}</span>
          </div>
        {/each}
      </div>
    {/each}
    <div style="height: {padBottom}px"></div>
  </div>

  <div class="footer">
    <span class="live"><span class="live-dot"></span>{t("logs.live")}</span>
    <span>{t("logs.tail")}</span>
    <span class="spacer"></span>
    <span>{t("logs.timestamps")}</span>
    <Switch size="small" tone="log" checked={timestamps} label={t("logs.timestamps")} onchange={(v) => (timestamps = v)} />
    <span>{t("logs.follow")}</span>
    <Switch size="small" tone="log" checked={follow} label={t("logs.follow")} onchange={setFollow} />
  </div>
</div>

<style>
  :global(html[data-view="logs"]),
  :global(html[data-view="logs"] body) {
    background: #14171c;
    color-scheme: dark;
  }

  .window {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: #14171c;
    color: #d7dce5;
  }

  .toolbar {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px 14px;
    background: #20242b;
    border-bottom: 1px solid #2f343d;
  }

  .tabs-row,
  .filter-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .filter-row {
    gap: 8px;
  }

  .tab,
  .tool,
  .level {
    flex: none;
    height: 28px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 6px;
    border: 1px solid #343a45;
    border-radius: 7px;
    color: #c3cad6;
    font-size: 12.5px;
    white-space: nowrap;
  }

  .tool {
    padding: 0 10px;
  }

  .tab.active,
  .tab.active:hover,
  .level.active,
  .level.active:hover {
    border-color: transparent;
    background: #3a4150;
    color: #fff;
    font-weight: 600;
  }

  .tab.static {
    cursor: default;
  }

  .tab-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }

  .tab:hover:not(:disabled),
  .tool:hover:not(:disabled),
  .level:hover:not(:disabled) {
    background-color: rgba(255, 255, 255, 0.08);
  }

  .spacer {
    flex: 1;
  }

  .flash {
    font-size: 12px;
    color: #3fcf7a;
  }

  .search {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 10px;
    box-sizing: border-box;
    border-radius: 7px;
    background: #14171c;
    border: 1px solid #343a45;
    color: #9aa4b5;
    font-size: 12.5px;
  }

  .search:focus-within {
    outline: 2px solid #6cb2ff;
    outline-offset: 1px;
  }

  .search.invalid {
    border-color: #ff9a92;
  }

  .search input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    outline: none;
    color: #d7dce5;
  }

  .invalid-text {
    flex: none;
    color: #ff9a92;
    font-size: 11.5px;
  }

  .levels {
    display: flex;
    gap: 4px;
  }

  .level {
    padding: 0 10px;
    font-size: 12px;
    font-weight: 600;
  }

  .level.warn {
    color: #f5b14c;
  }

  .level.error {
    color: #ff9a92;
  }

  .lines {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 10px 14px;
    font-size: 12px;
    line-height: 1.55;
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }

  .message {
    margin: 0;
    color: #8b93a3;
  }

  .message.error {
    color: #ffc2bd;
    font-family: var(--font);
  }

  .line {
    display: flex;
    gap: 10px;
    padding: 1px 0;
  }

  .time {
    flex: none;
    width: 88px;
    color: #8b93a3;
    font-variant-numeric: tabular-nums;
  }

  .source {
    flex: none;
    width: var(--label-width);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .level-tag {
    flex: none;
    width: 44px;
    font-weight: 600;
    color: #9aa4b5;
  }

  .text {
    flex: 1;
    min-width: 0;
    color: #d7dce5;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .line.warn .level-tag {
    color: #f5b14c;
  }

  .line.warn .text {
    color: #f3d79a;
  }

  .line.error .level-tag {
    color: #ff9a92;
  }

  .line.error .text {
    color: #ffc2bd;
  }

  .footer {
    flex: none;
    height: 34px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 14px;
    background: #20242b;
    border-top: 1px solid #2f343d;
    font-size: 12px;
    color: #9aa4b5;
  }

  .live {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .live-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #3fcf7a;
  }
</style>
