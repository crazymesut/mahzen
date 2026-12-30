/**
 * Panel state: what the core reports (engine, containers, images, volumes, networks,
 * disk usage) plus the UI choices of this session. Every launch starts the same way:
 * the containers tab, running containers only, every group collapsed. Actions report failures in
 * `notice`, the bar above the footer.
 */
import { t } from "../lib/i18n.svelte";
import { containers, disk, engine, errorMessage, events, images, networks, settings, updates, volumes } from "../lib/ipc";
import type {
  ContainerList,
  DiskUsage,
  DockerNetwork,
  EngineStatus,
  ImageList,
  Shell,
  UpdateInfo,
  UpdateProgress,
  Volume,
} from "../lib/types";

export type Notice = { kind: "error" | "info"; text: string };

export const TABS = ["containers", "images", "volumes", "networks", "disk"] as const;
export type Tab = (typeof TABS)[number];

/** A question that needs a yes before something happens. */
export interface Dialog {
  title: string;
  text: string;
  ok: string;
  run: () => Promise<unknown>;
}

class PanelStore {
  status = $state<EngineStatus>({ state: "stopped", version: null, socket: null, provider: null, error: null });
  list = $state<ContainerList>({ groups: [], running: 0, total: 0 });
  images = $state<ImageList>({ images: [], totalSize: 0, unused: 0, unusedSize: 0 });
  volumes = $state<Volume[]>([]);
  networks = $state<DockerNetwork[]>([]);
  /** The last measured disk usage; `null` until the first one arrives. */
  disk = $state<DiskUsage | null>(null);
  /** Something changed since the last measurement. */
  diskStale = $state(true);
  diskLoading = $state(false);
  diskError = $state<string | null>(null);
  tab = $state<Tab>("containers");
  dialog = $state<Dialog | null>(null);
  shell = $state<Shell>("auto");
  query = $state("");
  filter = $state<"running" | "all">("running");
  /** Groups the user opened, as `tab/group`; every other group is collapsed. */
  openGroups = $state<string[]>([]);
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

  openTab(tab: Tab) {
    if (tab === this.tab) return;
    this.tab = tab;
    this.query = "";
  }

  /** Is a group of the current tab open? A search opens all, so results never hide. */
  isOpen(key: string): boolean {
    return this.query.trim() !== "" || this.openGroups.includes(`${this.tab}/${key}`);
  }

  toggleGroup(key: string) {
    const id = `${this.tab}/${key}`;
    this.openGroups = this.openGroups.includes(id)
      ? this.openGroups.filter((k) => k !== id)
      : [...this.openGroups, id];
  }

  async loadDisk() {
    if (this.diskLoading) return;
    this.diskLoading = true;
    this.diskStale = false;
    try {
      const usage = await disk.usage();
      // The engine may have gone away while it was measuring.
      if (this.running) this.disk = usage;
      this.diskError = null;
    } catch (error) {
      this.diskError = errorMessage(error);
    } finally {
      this.diskLoading = false;
    }
  }

  #setStatus(status: EngineStatus) {
    this.status = status;
    if (!this.running) {
      this.disk = null;
      this.diskStale = true;
    }
  }

  async start() {
    // An event can arrive while the first fetch is still running; it is newer than
    // the fetch result, so the fetch must not overwrite it.
    const pushed = { status: false, list: false, images: false, volumes: false, networks: false };
    const unlisten = await Promise.all([
      events.engineStatus((status) => {
        pushed.status = true;
        this.#setStatus(status);
      }),
      events.containers((list) => {
        pushed.list = true;
        this.list = list;
        this.diskStale = true;
      }),
      events.images((list) => {
        pushed.images = true;
        this.images = list;
        this.diskStale = true;
      }),
      events.volumes((list) => {
        pushed.volumes = true;
        this.volumes = list;
        this.diskStale = true;
      }),
      events.networks((list) => {
        pushed.networks = true;
        this.networks = list;
      }),
      events.settingsChanged(({ settings }) => (this.shell = settings.shell)),
      events.update((update) => (this.update = update)),
      events.updateProgress((progress) => (this.updateProgress = progress)),
    ]);
    // Each result is shown as soon as it arrives: images can take a few seconds.
    await Promise.all([
      engine.status().then((status) => {
        if (!pushed.status) this.#setStatus(status);
      }),
      containers.list().then((list) => {
        if (!pushed.list) this.list = list;
      }),
      images.list().then((list) => {
        if (!pushed.images) this.images = list;
      }),
      volumes.list().then((list) => {
        if (!pushed.volumes) this.volumes = list;
      }),
      networks.list().then((list) => {
        if (!pushed.networks) this.networks = list;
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
    this.diskStale = true;
    this.refreshing = false;
  }
}

export const store = new PanelStore();

/** Key of a group in the collapsed list; standalone containers have no project. */
export function groupKey(project: string | null): string {
  return project ?? "\u0000standalone";
}

/** Which tool made a compose project: "docker compose" or the old "docker-compose". */
export function composeKind(project: string): string {
  const group = store.list.groups.find((g) => g.project === project);
  return t(group?.legacyCompose ? "group.composeLegacy" : "group.compose");
}

export function diskTotal(usage: DiskUsage): number {
  return usage.images.size + usage.volumes.size + usage.containers.size + usage.buildCache.size;
}

export function reclaimable(usage: DiskUsage): number {
  return (
    usage.images.reclaimable +
    usage.volumes.reclaimable +
    usage.containers.reclaimable +
    usage.buildCache.reclaimable
  );
}
