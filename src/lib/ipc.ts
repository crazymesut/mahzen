/**
 * Typed access to the Rust core: commands and events. Outside Tauri (a plain browser
 * previewing the UI) commands and events are served by sample data from `mock.ts`.
 */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type {
  Action,
  AppInfo,
  ContainerList,
  Detail,
  DiskUsage,
  DockerNetwork,
  EngineStatus,
  ImageList,
  Locale,
  LogLine,
  LogSession,
  LogTarget,
  PruneSummary,
  Settings,
  SettingsView,
  Stats,
  UpdateInfo,
  UpdateProgress,
  Volume,
} from "./types";

/** Download page for a release, used when the app cannot update itself. */
export const RELEASES_URL = "https://github.com/crazymesut/mahzen/releases/latest";

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    const { mockCall } = await import("./mock");
    return mockCall(command, args) as T;
  }
  return invoke<T>(command, args);
}

async function on<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (!isTauri()) {
    const { mockListen } = await import("./mock");
    return mockListen(event, handler as (payload: unknown) => void);
  }
  return listen<T>(event, (e) => handler(e.payload));
}

/** Turns a rejected command into the message the core wrote for the user. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

export const panel = {
  hide: () => call<void>("panel_hide"),
  /** Sizes the window to its content (logical pixels). */
  resize: (height: number) => call<void>("panel_resize", { height }),
};

export const app = {
  info: () => call<AppInfo>("app_info_get"),
  quit: () => call<void>("app_quit"),
  copy: (text: string) => call<void>("clipboard_write", { text }),
  openUrl: (url: string) => call<void>("open_url", { url }),
  openSettings: () => call<void>("settings_open"),
};

export const engine = {
  status: () => call<EngineStatus>("engine_status"),
  refresh: () => call<void>("engine_refresh"),
  toggle: (on: boolean) => call<void>("engine_toggle", { on }),
};

export const containers = {
  list: () => call<ContainerList>("containers_list"),
  action: (id: string, action: Action) => call<void>("container_action", { id, action }),
  groupAction: (project: string | null, action: Action) =>
    call<void>("group_action", { project, action }),
  stopAll: () => call<void>("containers_stop_all"),
  remove: (id: string) => call<void>("container_remove", { id }),
  prune: () => call<PruneSummary>("containers_prune"),
  detail: (id: string) => call<Detail>("container_detail", { id }),
  watchStats: (id: string) => call<void>("stats_watch", { id }),
  unwatchStats: (id: string) => call<void>("stats_unwatch", { id }),
  exec: (id: string) => call<void>("exec_open", { id }),
};

export const images = {
  list: () => call<ImageList>("images_list"),
  remove: (id: string) => call<void>("image_remove", { id }),
  prunePreview: () => call<PruneSummary>("images_prune_preview"),
  prune: () => call<PruneSummary>("images_prune"),
};

export const volumes = {
  list: () => call<Volume[]>("volumes_list"),
  remove: (name: string) => call<void>("volume_remove", { name }),
  /** Removes those of `names` that are still unused; returns how many. */
  prune: (names: string[]) => call<number>("volumes_prune", { names }),
};

export const networks = {
  list: () => call<DockerNetwork[]>("networks_list"),
  remove: (id: string) => call<void>("network_remove", { id }),
  prune: () => call<number>("networks_prune"),
};

export const disk = {
  /** Measures now; can take seconds. */
  usage: () => call<DiskUsage>("disk_usage"),
  pruneBuildCache: () => call<PruneSummary>("build_cache_prune"),
};

export const logs = {
  open: (target: LogTarget, focus: string | null) => call<void>("logs_open", { target, focus }),
  subscribe: () => call<LogSession>("logs_subscribe"),
  save: (name: string, text: string) => call<boolean>("logs_save", { name, text }),
};

export const settings = {
  get: () => call<SettingsView>("settings_get"),
  save: (value: Settings) => call<Settings>("settings_save", { settings: value }),
};

export const updates = {
  status: () => call<UpdateInfo | null>("update_status"),
  check: () => call<UpdateInfo | null>("update_check"),
  /** Downloads, installs and restarts; resolves only if something went wrong. */
  install: () => call<void>("update_install"),
};

export const events = {
  engineStatus: (handler: (status: EngineStatus) => void) => on("engine:status", handler),
  containers: (handler: (list: ContainerList) => void) => on("containers:list", handler),
  images: (handler: (list: ImageList) => void) => on("images:list", handler),
  volumes: (handler: (list: Volume[]) => void) => on("volumes:list", handler),
  networks: (handler: (list: DockerNetwork[]) => void) => on("networks:list", handler),
  stats: (handler: (stats: Stats) => void) => on("container:stats", handler),
  update: (handler: (update: UpdateInfo | null) => void) => on("update:available", handler),
  updateProgress: (handler: (progress: UpdateProgress) => void) => on("update:progress", handler),
  settingsChanged: (handler: (change: { settings: Settings; locale: Locale }) => void) =>
    on("settings:changed", handler),
  /** Log lines sent to this window only. */
  logLines: async (handler: (lines: LogLine[]) => void): Promise<UnlistenFn> => {
    if (!isTauri()) return on("logs:lines", handler);
    return getCurrentWebviewWindow().listen<LogLine[]>("logs:lines", (e) => handler(e.payload));
  },
};

/** Label of the window this UI runs in: `panel`, `settings` or `logs-<n>`. */
export function windowLabel(): string {
  if (!isTauri()) {
    const view = new URLSearchParams(location.search).get("view");
    return view === "logs" ? "logs-0" : (view ?? "panel");
  }
  return getCurrentWebviewWindow().label;
}

export async function setWindowTitle(title: string) {
  if (isTauri()) await getCurrentWebviewWindow().setTitle(title);
  else document.title = title;
}
