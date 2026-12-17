/**
 * Panel state: what the core reports (engine, containers, images) plus the UI
 * choices of this session. Every launch starts the same way: running containers
 * only, every group and the images section collapsed. Actions report failures in
 * `notice`, the bar above the footer.
 */
import { containers, engine, errorMessage, events, images, settings, updates } from "../lib/ipc";
import type { ContainerList, EngineStatus, ImageList, Shell, UpdateInfo, UpdateProgress } from "../lib/types";

export type Notice = { kind: "error" | "info"; text: string };

class PanelStore {
  status = $state<EngineStatus>({ state: "stopped", version: null, socket: null, provider: null, error: null });
  list = $state<ContainerList>({ groups: [], running: 0, total: 0 });
  images = $state<ImageList>({ images: [], totalSize: 0, unused: 0, unusedSize: 0 });
  shell = $state<Shell>("auto");
  query = $state("");
  filter = $state<"running" | "all">("running");
  /** Groups the user opened; every other group is collapsed. */
  openGroups = $state<string[]>([]);
  imagesOpen = $state(false);
  /** Image groups the user opened, by `imageGroupKey`; the rest are collapsed. */
  openImageGroups = $state<string[]>([]);
  expanded = $state<string | null>(null);
  /** Ids of containers with an action in flight. */
  busy = $state<string[]>([]);
  notice = $state<Notice | null>(null);
  refreshing = $state(false);
  /** A newer release, from the core's periodic check. */
  update = $state<UpdateInfo | null>(null);
  /** Set while an update downloads. */
  updateProgress = $state<UpdateProgress | null>(null);
  /** The version the user put off with "Later"; it stays hidden until the next one. */
  updateDismissed = $state<string | null>(null);

  #noticeTimer: ReturnType<typeof setTimeout> | undefined;

  get running(): boolean {
    return this.status.state === "running";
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
      events.update((update) => (this.update = update)),
      events.updateProgress((progress) => (this.updateProgress = progress)),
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
      updates.status().then((update) => (this.update ??= update)),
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
