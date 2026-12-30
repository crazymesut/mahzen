<script lang="ts">
  import { t } from "./i18n.svelte";

  /** A modal question over the panel. Esc and "Cancel" close it; the confirm button has focus. */
  let {
    title,
    text,
    confirmLabel,
    onconfirm,
    oncancel,
    danger = true,
  }: {
    title: string;
    text: string;
    confirmLabel: string;
    onconfirm: () => void;
    oncancel: () => void;
    danger?: boolean;
  } = $props();

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.stopPropagation();
      oncancel();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onkeydown={onKeydown}>
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="dialog-title" aria-describedby="dialog-text">
    <h2 id="dialog-title" class="title">{title}</h2>
    <p id="dialog-text" class="text">{text}</p>
    <div class="actions">
      <button class="btn" onclick={oncancel}>{t("confirm.cancel")}</button>
      <!-- svelte-ignore a11y_autofocus -->
      <button class={["btn primary", { danger }]} onclick={onconfirm} autofocus>{confirmLabel}</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 10;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    background: var(--backdrop);
    border-radius: inherit;
  }

  .dialog {
    width: 100%;
    max-width: 300px;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 16px;
    text-align: center;
    background: var(--dialog-bg);
    border: 1px solid var(--surface-border);
    border-radius: 12px;
    box-shadow: 0 12px 32px rgba(20, 30, 50, 0.28);
  }

  .title {
    margin: 0;
    font-size: 13.5px;
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  .text {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-muted);
  }

  .actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 8px;
  }

  .btn {
    height: 30px;
    border-radius: 8px;
    border: 1px solid var(--surface-border);
    background: var(--surface);
    font-size: 12.5px;
    font-weight: 600;
  }

  .btn.primary {
    border-color: transparent;
    background: var(--accent);
    color: #fff;
  }

  .btn.primary.danger {
    background: var(--danger-solid);
  }

  .btn.primary:hover {
    background-color: var(--accent);
    filter: brightness(1.08);
  }

  .btn.primary.danger:hover {
    background-color: var(--danger-solid);
  }
</style>
