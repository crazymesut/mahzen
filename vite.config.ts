import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [svelte()],
  // Rust derleme hataları Vite çıktısının altında kaybolmasın.
  clearScreen: false,
  server: {
    // tauri.conf.json içindeki devUrl bu porta bakar; başka porta kaymasın.
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
