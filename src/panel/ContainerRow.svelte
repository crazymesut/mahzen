<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n.svelte";
  import { address, isHttp, published, url } from "../lib/ports";
  import type { Container } from "../lib/types";
  import { copy, openExec, openLogs, openUrl, start, stop } from "./actions";
  import ContainerDetail from "./ContainerDetail.svelte";
  import { askRemoveContainer } from "./dialogs";
  import { store } from "./store.svelte";

  let { container }: { container: Container } = $props();

  const expanded = $derived(store.expanded === container.id);
  const busy = $derived(store.busy.includes(container.id));
  const ports = $derived(published(container.ports));

  function toggle() {
    store.expanded = expanded ? null : container.id;
  }

  /** A click handler that does not also toggle the row. */
  function only(handler: () => unknown) {
    return (event: MouseEvent) => {
      event.stopPropagation();
      handler();
    };
  }
</script>

{#if expanded}
  <ContainerDetail {container} onclose={toggle} />
{:else}
  <!-- The whole row toggles the details; the name button gives keyboard access. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="row" onclick={toggle}>
    <span class={["dot", { on: container.running }]}></span>
    <div class="info">
      <button class="name" onclick={only(toggle)} aria-expanded="false" title={t("container.details")}>
        {container.name}
      </button>
      <div class="sub">
        <span class="image">{container.image}</span>
        {#each ports as port (`${port.public}/${port.protocol}`)}
          {#if isHttp(port)}
            <button class="chip mono" title={t("container.openInBrowser")} onclick={only(() => openUrl(url(port)))}>
              :{port.public}
            </button>
          {:else}
            <button class="chip mono" title={t("detail.copyAddress")} onclick={only(() => copy(address(port)))}>
              :{port.public}
            </button>
          {/if}
        {/each}
      </div>
    </div>
    <div class="actions">
      {#if container.running}
        <button class="icon" aria-label={t("container.logs")} title={t("container.logs")} onclick={only(() => openLogs(container))}>
          <Icon name="logs" size={16} strokeWidth={1.9} />
        </button>
        <button class="icon" aria-label={t("container.exec")} title={t("container.exec")} onclick={only(() => openExec(container))}>
          <Icon name="terminal" size={16} strokeWidth={1.9} />
        </button>
        <button class="icon amber" aria-label={t("container.stop")} title={t("container.stop")} disabled={busy} onclick={only(() => stop(container))}>
          <Icon name="stop" size={13} />
        </button>
      {:else}
        <button class="icon green" aria-label={t("container.start")} title={t("container.start")} disabled={busy} onclick={only(() => start(container))}>
          <Icon name="play" size={15} />
        </button>
        {#if container.unused}
          {const label = $derived(t("usage.remove", { name: container.name }))}
          <button class="icon danger" aria-label={label} title={label} disabled={busy} onclick={only(() => askRemoveContainer(container))}>
            <Icon name="trash" size={15} strokeWidth={1.9} />
          </button>
        {/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px 8px 16px;
    border-bottom: 1px solid var(--row-border);
  }

  .row:hover {
    background: var(--hover);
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

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .name {
    align-self: flex-start;
    max-width: 100%;
    font-size: 13.5px;
    font-weight: 600;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    border-radius: 4px;
  }

  .name:hover:not(:disabled) {
    background: none;
  }

  .sub {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .image {
    min-width: 0;
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chip {
    flex: none;
    padding: 1px 6px;
    border-radius: 5px;
    font-size: 11.5px;
    color: var(--accent);
    background: var(--chip-bg);
  }

  .chip:hover:not(:disabled) {
    background-color: var(--chip-bg);
    filter: brightness(0.94);
  }

  .actions {
    flex: none;
    display: flex;
    align-items: center;
  }

  .icon {
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    color: var(--text-muted);
  }

  .icon.amber {
    color: var(--amber);
  }

  .icon.green {
    color: var(--ok-text);
  }

  .icon.danger {
    color: var(--danger);
  }
</style>
