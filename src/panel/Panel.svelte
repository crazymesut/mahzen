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

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      panel.hide().catch((error) => console.error("Panel gizlenemedi:", error));
    }
  }

  function quit() {
    app.quit().catch((error) => console.error("Uygulamadan çıkılamadı:", error));
  }
</script>

<svelte:window onkeydown={onKeydown} />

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
    <button class="quit" onclick={quit}>Çıkış</button>
  </footer>
</main>

<style>
  .panel {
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

  .quit {
    height: 28px;
    padding: 0 10px;
    border-radius: 7px;
    font-size: 12.5px;
  }
</style>
