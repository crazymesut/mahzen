<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { formatNumber, t } from "../lib/i18n.svelte";
  import { containers as api } from "../lib/ipc";
  import type { Action, Container, Group } from "../lib/types";
  import ContainerRow from "./ContainerRow.svelte";
  import { askPruneContainers } from "./dialogs";
  import GroupHead from "./GroupHead.svelte";
  import { composeKind, groupKey, store } from "./store.svelte";

  /**
   * `visible` are the group's containers left after the filter and the search. Unused
   * containers are a group of their own here, though the core lists them as standalone.
   */
  let { group, visible, unused = false }: { group: Group; visible: Container[]; unused?: boolean } = $props();

  const key = $derived(unused ? "\u0000unused" : groupKey(group.project));
  const open = $derived(store.isOpen(key));
  const total = $derived(group.containers.length);
  const busy = $derived(store.busy.includes(key));

  function run(action: Action) {
    store.run([key], () => api.groupAction(group.project, action));
  }
</script>

<div>
  {#if unused}
    <GroupHead
      name={t("group.unused")}
      kind={t("group.unusedKind")}
      pill={t("group.stopped", { count: formatNumber(total) })}
      tone="amber"
      {open}
      ontoggle={() => store.toggleGroup(key)}
    >
      {#if !store.query.trim()}
        <button class="clean" onclick={() => askPruneContainers(total)}>{t("group.clean")}</button>
      {/if}
    </GroupHead>
  {:else}
    <GroupHead
      name={group.project ?? t("group.standalone")}
      kind={group.project ? composeKind(group.project) : t("group.standaloneKind")}
      pill="{formatNumber(group.running)}/{formatNumber(total)}"
      tone={group.running > 0 ? "ok" : "plain"}
      {open}
      ontoggle={() => store.toggleGroup(key)}
    >
      <!-- Starting the standalone group would start the unused ones, shown elsewhere. -->
      {#if group.project && group.running < total}
        <button class="icon green" aria-label={t("group.start")} title={t("group.start")} disabled={busy} onclick={() => run("start")}>
          <Icon name="play" size={14} />
        </button>
      {/if}
      {#if group.project || group.running > 0}
        <button class="icon blue" aria-label={t("group.restart")} title={t("group.restart")} disabled={busy} onclick={() => run("restart")}>
          <Icon name="refresh" size={15} strokeWidth={2.2} />
        </button>
      {/if}
      {#if group.running > 0}
        <button class="icon amber" aria-label={t("group.stop")} title={t("group.stop")} disabled={busy} onclick={() => run("stop")}>
          <Icon name="stop" size={13} />
        </button>
      {/if}
    </GroupHead>
  {/if}
  {#if open}
    {#each visible as container (container.id)}
      <ContainerRow {container} />
    {/each}
  {/if}
</div>

<style>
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
