import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [svelte()],
  // Keep Rust build errors from being cleared away by Vite output.
  clearScreen: false,
  // Pre-bundle the Tauri API so the first dev load is not interrupted by a reload.
  optimizeDeps: {
    include: ["@tauri-apps/api/core", "@tauri-apps/api/event", "@tauri-apps/api/webviewWindow"],
  },
  server: {
    // devUrl in tauri.conf.json points at this port; never fall back to another.
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
