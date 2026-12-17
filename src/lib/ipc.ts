import { invoke, isTauri } from "@tauri-apps/api/core";

/**
 * Rust tarafındaki bir komutu çağırır. Arayüz Tauri dışında (düz tarayıcıda)
 * önizlenirken komut atlanır ve `undefined` döner.
 */
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> {
  if (!isTauri()) return undefined;
  return invoke<T>(command, args);
}

export const panel = {
  /** Panelin arkasında cam malzeme var mı? */
  glass: () => call<boolean>("panel_glass"),
  hide: () => call<void>("panel_hide"),
  /** Pencereyi içeriğin yüksekliğine getirir (mantıksal piksel). */
  resize: (height: number) => call<void>("panel_resize", { height }),
};

export const app = {
  quit: () => call<void>("app_quit"),
};
