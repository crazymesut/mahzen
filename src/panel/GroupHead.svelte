<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n.svelte";

  let {
    name,
    kind,
    pill,
    tone = "plain",
    open,
    ontoggle,
    children,
  }: {
    name: string;
    kind: string;
    pill: string;
    tone?: "plain" | "ok" | "amber";
    open: boolean;
    ontoggle: () => void;
    /** Buttons at the right end. */
    children?: Snippet;
  } = $props();
</script>

<div class="head">
  <button class="toggle" aria-label={t("group.toggleNamed", { name })} aria-expanded={open} onclick={ontoggle}>
    <Icon name="chevron" size={14} strokeWidth={2.6} style="transform: rotate({open ? 90 : 0}deg)" />
  </button>
  <span class="name" title={name}>{name}</span>
  <span class="kind">{kind}</span>
  <span class="pill {tone}">{pill}</span>
  <span class="spacer"></span>
  {@render children?.()}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 28px;
    padding: 7px 10px 7px 8px;
    background: var(--group-bg);
    border-bottom: 1px solid var(--surface-border);
  }

  .toggle {
    flex: none;
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    color: var(--text-muted);
  }

  .name {
    min-width: 0;
    font-size: 13px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .kind {
    flex: none;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .pill {
    flex: none;
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 11.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--pill-text);
    background: var(--pill-bg);
  }

  .pill.ok {
    color: var(--ok-text);
    background: var(--ok-bg);
  }

  .pill.amber {
    color: var(--amber-text);
    background: var(--amber-bg);
  }

  .spacer {
    flex: 1;
  }

  .head :global(.clean) {
    flex: none;
    height: 28px;
    padding: 0 8px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    color: var(--amber);
  }
</style>
