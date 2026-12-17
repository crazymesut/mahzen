<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { formatNumber, t } from "../lib/i18n.svelte";
  import { containers as api } from "../lib/ipc";
  import type { Action, Container, Group } from "../lib/types";
  import ContainerRow from "./ContainerRow.svelte";
  import { groupKey, store } from "./store.svelte";

  /** `visible` are the group's containers left after the filter and the search. */
  let { group, visible }: { group: Group; visible: Container[] } = $props();

  const key = $derived(groupKey(group.project));
  // A search opens every matching group so results are never hidden.
  const open = $derived(store.query.trim() !== "" || !store.closedGroups.includes(key));
  const total = $derived(group.containers.length);
  const busy = $derived(store.busy.includes(key));

  function toggle() {
    store.closedGroups = store.closedGroups.includes(key)
      ? store.closedGroups.filter((k) => k !== key)
      : [...store.closedGroups, key];
    store.persist();
  }

  function run(action: Action) {
    store.run([key], () => api.groupAction(group.project, action));
  }
</script>

<div>
  <div class="head">
    <button class="toggle" aria-label={t("group.toggle")} aria-expanded={open} onclick={toggle}>
      <Icon name="chevron" size={14} strokeWidth={2.6} style="transform: rotate({open ? 90 : 0}deg)" />
    </button>
    <span class="name">{group.project ?? t("group.standalone")}</span>
    <span class="kind">{group.project ? t("group.compose") : t("group.standaloneKind")}</span>
    <span class="count" class:idle={group.running === 0}>
      {formatNumber(group.running)}/{formatNumber(total)}
    </span>
    <span class="spacer"></span>
    {#if group.running < total}
      <button class="icon green" aria-label={t("group.start")} title={t("group.start")} disabled={busy} onclick={() => run("start")}>
        <Icon name="play" size={14} />
      </button>
    {/if}
    <button class="icon blue" aria-label={t("group.restart")} title={t("group.restart")} disabled={busy} onclick={() => run("restart")}>
      <Icon name="refresh" size={15} strokeWidth={2.2} />
    </button>
    {#if group.running > 0}
      <button class="icon amber" aria-label={t("group.stop")} title={t("group.stop")} disabled={busy} onclick={() => run("stop")}>
        <Icon name="stop" size={13} />
      </button>
    {/if}
  </div>
  {#if open}
    {#each visible as container (container.id)}
      <ContainerRow {container} />
    {/each}
  {/if}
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
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    color: var(--text-muted);
  }

  .name {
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

  .count {
    flex: none;
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 11.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--ok-text);
    background: var(--ok-bg);
  }

  .count.idle {
    color: var(--pill-text);
    background: var(--pill-bg);
  }

  .spacer {
    flex: 1;
  }

  .icon {
    flex: none;
    width: 28px;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 7px;
  }

  .green {
    color: var(--ok-text);
  }

  .blue {
    color: var(--accent);
  }

  .amber {
    color: var(--amber);
  }
</style>
