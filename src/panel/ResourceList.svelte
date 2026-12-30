<script lang="ts" module>
  import type { Users } from "../lib/types";

  /** An image, a volume or a network, as one row of its tab. */
  export interface Resource extends Users {
    id: string;
    name: string;
    /** Tooltip of the name. */
    title: string;
    /** Second line, such as the size. */
    detail: string;
    /** Bytes, when known; summed up in the group headers. */
    size: number | null;
    /** What to say when nothing uses it. */
    unusedLabel: string;
    /** Docker's own; cannot be removed. */
    system?: boolean;
    onremove: () => void;
  }
</script>

<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { formatNumber, formatSize, t, tn } from "../lib/i18n.svelte";
  import GroupHead from "./GroupHead.svelte";
  import { composeKind, store } from "./store.svelte";

  let {
    items,
    countKey,
    onprune,
  }: {
    /** Already filtered by the search. */
    items: Resource[];
    /** Text key of "{count} images". */
    countKey: string;
    onprune: (count: number) => void;
  } = $props();

  type Section = { key: string; name: string; kind: string; items: Resource[]; unused?: boolean };

  /**
   * One group per compose project, then standalone, Docker's own and unused. What
   * several projects use is listed under each of them.
   */
  const sections = $derived.by(() => {
    const own = items.filter((item) => !item.system);
    const projects = [...new Set(own.flatMap((item) => item.projects))].sort();
    const result: Section[] = projects.map((project) => ({
      key: `project:${project}`,
      name: project,
      kind: composeKind(project),
      items: own.filter((item) => item.projects.includes(project)),
    }));
    result.push(
      {
        key: "standalone",
        name: t("group.standalone"),
        kind: t("group.standaloneKind"),
        items: own.filter((item) => item.standalone),
      },
      {
        key: "system",
        name: t("group.system"),
        kind: t("group.systemKind"),
        items: items.filter((item) => item.system),
      },
      {
        key: "unused",
        name: t("group.unused"),
        kind: t("group.unusedKind"),
        items: own.filter((item) => item.usedBy.length === 0),
        unused: true,
      },
    );
    return result.filter((section) => section.items.length > 0);
  });

  function summary(items: Resource[]): string {
    const count = tn(countKey, items.length);
    const known = items.filter((item) => item.size !== null);
    if (known.length === 0) return count;
    return `${count} · ${formatSize(known.reduce((sum, item) => sum + (item.size ?? 0), 0))}`;
  }

  function usage(item: Resource): string {
    if (item.usedBy.length === 0) return item.system ? "" : item.unusedLabel;
    if (item.usedBy.length === 1) return item.usedBy[0];
    return t("usage.many", { count: formatNumber(item.usedBy.length) });
  }

  /** The groups an item appears in, when that is more than one. */
  function sharedWith(item: Resource): string[] {
    if (item.system) return [];
    const places = item.standalone ? [...item.projects, t("group.standalone")] : item.projects;
    return places.length > 1 ? places : [];
  }
</script>

{#each sections as section (section.key)}
  {const open = $derived(store.isOpen(section.key))}
  <div>
    <GroupHead
      name={section.name}
      kind={section.kind}
      pill={summary(section.items)}
      tone={section.unused ? "amber" : "plain"}
      {open}
      ontoggle={() => store.toggleGroup(section.key)}
    >
      <!-- A search may hide some of them, and the cleanup takes them all. -->
      {#if section.unused && !store.query.trim()}
        <button class="clean" onclick={() => onprune(section.items.length)}>{t("group.clean")}</button>
      {/if}
    </GroupHead>
    {#if open}
      {#each section.items as item (item.id)}
        {const use = $derived(usage(item))}
        {const shared = $derived(sharedWith(item))}
        <div class="row">
          <div class="info">
            <span class="name" title={item.title}>{item.name}</span>
            <span class="meta">
              <span class="detail">{item.detail}</span>
              {#if use}
                <span class={["badge", { used: item.usedBy.length > 0 }]} title={item.usedBy.join(", ")}>{use}</span>
              {/if}
              {#if shared.length > 0}
                <span class="badge shared" title={shared.join(", ")}>{tn("usage.shared", shared.length)}</span>
              {/if}
            </span>
          </div>
          {#if section.unused}
            <button
              class="remove"
              aria-label={t("usage.remove", { name: item.name })}
              title={t("usage.remove", { name: item.name })}
              disabled={store.busy.includes(item.id)}
              onclick={item.onremove}
            >
              <Icon name="trash" size={15} strokeWidth={1.9} />
            </button>
          {/if}
        </div>
      {/each}
    {/if}
  </div>
{/each}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 52px;
    box-sizing: border-box;
    padding: 7px 10px 7px 16px;
    border-bottom: 1px solid var(--row-border);
  }

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .name {
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .meta {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .detail {
    flex: none;
    font-size: 12px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .badge {
    min-width: 0;
    padding: 1px 6px;
    border-radius: 5px;
    font-size: 11px;
    font-weight: 600;
    color: var(--amber-text);
    background: var(--amber-bg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .badge.used {
    color: var(--ok-text);
    background: var(--ok-bg);
  }

  .badge.shared {
    flex: none;
    color: var(--pill-text);
    background: var(--pill-bg);
  }

  .remove {
    flex: none;
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    color: var(--danger);
  }
</style>
