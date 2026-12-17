/**
 * Panel state: what the core reports (engine, containers, images) plus UI choices
 * that survive a restart (filter, collapsed groups). Actions report failures in
 * `notice`, the bar above the footer.
 */
import { containers, engine, errorMessage, events, images, settings } from "../lib/ipc";
import type { ContainerList, EngineStatus, ImageList, Shell } from "../lib/types";

const STORAGE_KEY = "mahzen.panel";

interface Saved {
  filter: "running" | "all";
  closedGroups: string[];
  imagesOpen: boolean;
}

function load(): Saved {
  const fallback: Saved = { filter: "all", closedGroups: [], imagesOpen: true };
  try {
    return { ...fallback, ...JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") };
  } catch {
    return fallback;
  }
}

export type Notice = { kind: "error" | "info"; text: string };

class PanelStore {
  status = $state<EngineStatus>({ state: "stopped", version: null, socket: null, provider: null, error: null });
  list = $state<ContainerList>({ groups: [], running: 0, total: 0 });
  images = $state<ImageList>({ images: [], totalSize: 0, unused: 0, unusedSize: 0 });
  shell = $state<Shell>("auto");
  query = $state("");
  filter = $state<"running" | "all">(load().filter);
  closedGroups = $state<string[]>(load().closedGroups);
  imagesOpen = $state(load().imagesOpen);
  expanded = $state<string | null>(null);
  /** Ids of containers with an action in flight. */
  busy = $state<string[]>([]);
  notice = $state<Notice | null>(null);
  refreshing = $state(false);

  #noticeTimer: ReturnType<typeof setTimeout> | undefined;

  get running(): boolean {
    return this.status.state === "running";
  }

  persist() {
    const saved: Saved = { filter: this.filter, closedGroups: this.closedGroups, imagesOpen: this.imagesOpen };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(saved));
  }

  async start() {
    // An event can arrive while the first fetch is still running; it is newer than
    // the fetch result, so the fetch must not overwrite it.
    const pushed = { status: false, list: false, images: false };
    const unlisten = await Promise.all([
      events.engineStatus((status) => {
        pushed.status = true;
        this.status = status;
      }),
      events.containers((list) => {
        pushed.list = true;
        this.list = list;
      }),
      events.images((list) => {
        pushed.images = true;
        this.images = list;
      }),
      events.settingsChanged(({ settings }) => (this.shell = settings.shell)),
    ]);
    // Each result is shown as soon as it arrives: images can take a few seconds.
    await Promise.all([
      engine.status().then((status) => {
        if (!pushed.status) this.status = status;
      }),
      containers.list().then((list) => {
        if (!pushed.list) this.list = list;
      }),
      images.list().then((list) => {
        if (!pushed.images) this.images = list;
      }),
      settings.get().then((view) => (this.shell = view.settings.shell)),
    ]);
    return () => unlisten.forEach((stop) => stop());
  }

  show(notice: Notice) {
    this.notice = notice;
    clearTimeout(this.#noticeTimer);
    if (notice.kind === "info") this.#noticeTimer = setTimeout(() => (this.notice = null), 4000);
  }

  /** Runs an action, marking `ids` busy and showing its error if it fails. */
  async run(ids: string[], action: () => Promise<unknown>) {
    this.busy = [...this.busy, ...ids];
    try {
      await action();
    } catch (error) {
      this.show({ kind: "error", text: errorMessage(error) });
    } finally {
      this.busy = this.busy.filter((id) => !ids.includes(id));
    }
  }

  async refresh() {
    this.refreshing = true;
    await this.run([], () => engine.refresh());
    this.refreshing = false;
  }
}

export const store = new PanelStore();

/** Key of a group in the collapsed list; standalone containers have no project. */
export function groupKey(project: string | null): string {
  return project ?? "\u0000standalone";
}
