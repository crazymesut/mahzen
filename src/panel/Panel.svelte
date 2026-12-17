<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { app, panel } from "../lib/ipc";

  let root: HTMLElement;

  // Pencere panelin kendisidir: içerik büyüyüp küçüldükçe pencere de aynı yüksekliğe gelir.
  $effect(() => {
    const observer = new ResizeObserver(([entry]) => {
      const height = Math.ceil(entry.borderBoxSize[0].blockSize);
      panel.resize(height).catch((error) => console.error("Panel boyutu ayarlanamadı:", error));
    });
    observer.observe(root);
    return () => observer.disconnect();
  });

  $effect(() => {
    panel
      .glass()
      .then((glass) => {
        if (glass) document.documentElement.dataset.glass = "";
      })
      .catch((error) => console.error("Cam görünümü sorgulanamadı:", error));
  });

  // "Çıkış" uygulamayı tamamen kapatır; yanlışlıkla basılmasın diye önce onay istenir.
  let confirmingQuit = $state(false);

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    // Onay açıkken Esc yalnızca onayı kapatır, panel açık kalır.
    if (confirmingQuit) {
      confirmingQuit = false;
      return;
    }
    closePanel();
  }

  function closePanel() {
    panel.hide().catch((error) => console.error("Panel gizlenemedi:", error));
  }

  function quit() {
    app.quit().catch((error) => console.error("Uygulamadan çıkılamadı:", error));
  }
</script>

<!-- Panel gizlenince yarım kalan onay bir sonraki açılışta karşına çıkmasın. -->
<svelte:window onkeydown={onKeydown} onblur={() => (confirmingQuit = false)} />

<main class="panel" bind:this={root}>
  <header class="head">
    <span class="logo"><Icon name="cube" size={22} strokeWidth={1.8} /></span>
    <h1 class="title">Mahzen</h1>
  </header>

  <section class="list" aria-label="Konteynerler">
    <div class="empty">
      <span class="empty-icon"><Icon name="cube" size={34} strokeWidth={1.6} /></span>
      <span class="empty-title">Henüz konteyner yok</span>
      <span class="empty-text">Konteynerler burada listelenecek.</span>
    </div>
  </section>

  <footer class="foot">
    <span class="summary"></span>
    <button class="foot-btn" onclick={closePanel} title="Paneli gizler (Esc)">Kapat</button>
    <button class="foot-btn" onclick={() => (confirmingQuit = true)} title="Mahzen'i tamamen kapatır">
      Çıkış
    </button>
  </footer>

  {#if confirmingQuit}
    <div class="backdrop">
      <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="quit-q" aria-describedby="quit-d">
        <h2 id="quit-q" class="dialog-title">Çıkmak istediğine emin misin?</h2>
        <p id="quit-d" class="dialog-text">
          Simge menü çubuğundan kalkar. Çalışan konteynerler etkilenmez.
        </p>
        <div class="dialog-actions">
          <button class="dialog-btn" onclick={() => (confirmingQuit = false)}>Vazgeç</button>
          <!-- svelte-ignore a11y_autofocus -->
          <button class="dialog-btn primary" onclick={quit} autofocus>Evet, çık</button>
        </div>
      </div>
    </div>
  {/if}
</main>

<style>
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    width: 100%;
    overflow: hidden;
    background: var(--panel-bg);
    border: 1px solid var(--panel-border);
    border-radius: var(--panel-radius);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    box-sizing: border-box;
    /* 30 px'lik düğme satırı + tasarımdaki 12/8 px dolgu. */
    height: 50px;
    padding: 12px 12px 8px 16px;
  }

  .logo {
    display: flex;
    color: var(--accent);
  }

  .title {
    flex: 1;
    margin: 0;
    font-size: 15px;
    font-weight: 700;
  }

  .list {
    max-height: 600px;
    overflow-y: auto;
    background: var(--surface);
    border-top: 1px solid var(--surface-border);
    border-bottom: 1px solid var(--surface-border);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 56px 32px;
    text-align: center;
  }

  .empty-icon {
    display: flex;
    color: var(--text-faint);
  }

  .empty-title {
    font-size: 14px;
    font-weight: 600;
  }

  .empty-text {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-muted);
  }

  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px 10px 16px;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .summary {
    flex: 1;
    font-variant-numeric: tabular-nums;
  }

  .foot-btn {
    flex: none;
    height: 28px;
    padding: 0 10px;
    border-radius: 7px;
    font-size: 12.5px;
  }

  .backdrop {
    position: absolute;
    inset: 0;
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

  .dialog-title {
    margin: 0;
    font-size: 13.5px;
    font-weight: 700;
  }

  .dialog-text {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-muted);
  }

  .dialog-actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 8px;
  }

  .dialog-btn {
    height: 30px;
    border-radius: 8px;
    border: 1px solid var(--surface-border);
    background: var(--surface);
    font-size: 12.5px;
    font-weight: 600;
  }

  .dialog-btn.primary {
    border-color: transparent;
    background: var(--danger-solid);
    color: #fff;
  }

  .dialog-btn.primary:hover {
    filter: brightness(1.08);
  }
</style>
