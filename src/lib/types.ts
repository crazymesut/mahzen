/** Shapes of the data the core sends; they mirror the Rust structs (camelCase). */

export type Locale = "en" | "tr";

export type EngineState = "running" | "stopped" | "starting" | "stopping";

export interface EngineStatus {
  state: EngineState;
  version: string | null;
  socket: string | null;
  provider: { id: string; name: string } | null;
  error: string | null;
}

export interface Port {
  private: number;
  public: number | null;
  ip: string | null;
  protocol: string;
}

export interface Container {
  id: string;
  name: string;
  image: string;
  imageId: string;
  state: string;
  status: string;
  running: boolean;
  ports: Port[];
  project: string | null;
  service: string | null;
  /** Made by the old `docker-compose` (v1). */
  legacyCompose: boolean;
  /** Stopped and outside any compose project. */
  unused: boolean;
  created: number;
}

export interface Group {
  project: string | null;
  legacyCompose: boolean;
  containers: Container[];
  running: number;
}

export interface ContainerList {
  groups: Group[];
  running: number;
  total: number;
}

export interface Network {
  name: string;
  ip: string | null;
}

export interface Detail {
  id: string;
  name: string;
  image: string;
  running: boolean;
  startedAt: string | null;
  ports: Port[];
  networks: Network[];
  composeFile: string | null;
  domains: string[];
}

export interface Stats {
  id: string;
  cpu: number;
  memoryUsed: number;
  memoryLimit: number;
}

/** Who uses an image, a volume or a network. */
export interface Users {
  /** Names of the containers, running or not. */
  usedBy: string[];
  /** Compose projects of those containers, sorted. */
  projects: string[];
  /** A container outside any compose project is among them. */
  standalone: boolean;
}

export interface Image extends Users {
  id: string;
  name: string | null;
  tags: string[];
  size: number;
  created: number;
  dangling: boolean;
}

export interface ImageList {
  images: Image[];
  totalSize: number;
  unused: number;
  unusedSize: number;
}

export interface Volume extends Users {
  name: string;
  driver: string;
  anonymous: boolean;
}

export interface DockerNetwork extends Users {
  id: string;
  name: string;
  driver: string;
  subnet: string | null;
  /** One of Docker's own networks, which cannot be removed. */
  system: boolean;
}

export interface DiskShare {
  count: number;
  size: number;
  /** How many of them the cleanup removes, and the space that frees. */
  unused: number;
  reclaimable: number;
}

export interface DiskUsage {
  images: DiskShare;
  volumes: DiskShare;
  containers: DiskShare;
  buildCache: DiskShare;
  /** Size by volume name; volumes the engine could not measure are left out. */
  volumeSizes: Record<string, number>;
}

export interface PruneSummary {
  count: number;
  size: number;
  /** `size` is a floor: shared layers that also go are not counted. */
  atLeast: boolean;
}

export type Action = "start" | "stop" | "restart";

export type LogTarget = { kind: "container"; id: string } | { kind: "group"; project: string | null };

export interface LogSource {
  id: string;
  name: string;
  label: string;
}

export interface LogSession {
  title: string;
  sources: LogSource[];
  focus: string | null;
}

export type Level = "info" | "warn" | "error";

export interface LogLine {
  source: number;
  time: string | null;
  level: Level;
  text: string;
}

export type Shell = "auto" | "sh" | "bash" | "zsh";

export interface CommandOverride {
  start?: string | null;
  stop?: string | null;
}

export interface Settings {
  language: string;
  launchAtLogin: boolean;
  showRunningCount: boolean;
  notifyOnCrash: boolean;
  checkUpdates: boolean;
  shortcut: string;
  terminal: string;
  shell: Shell;
  provider: string | null;
  commands: Record<string, CommandOverride>;
}

export interface ProviderInfo {
  id: string;
  name: string;
  host: string;
  socket: string;
  installed: boolean;
  defaultStart: string;
  defaultStop: string;
  start: string;
  stop: string;
}

export interface TerminalSpec {
  id: string;
  name: string;
}

export interface SettingsView {
  settings: Settings;
  terminals: TerminalSpec[];
  providers: ProviderInfo[];
  dockerHost: string | null;
  connectedHost: string | null;
}

/** A newer Mahzen release found on GitHub. */
export interface UpdateInfo {
  version: string;
  currentVersion: string;
  notes: string | null;
  /** False when the running copy cannot replace itself (then offer the download page). */
  canInstall: boolean;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export interface AppInfo {
  locale: Locale;
  locales: Locale[];
  platform: "macos" | "windows" | "linux";
  version: string;
  glass: boolean;
}
