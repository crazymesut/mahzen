/**
 * Sample data for previewing the UI in a plain browser (`pnpm dev`, then open
 * localhost:1420). Never loaded inside the app. `?engine=off` shows the engine as
 * stopped; `?view=settings` and `?view=logs` open the other windows; `?update=1`
 * announces a new release.
 */
import type {
  Container,
  ContainerList,
  DiskUsage,
  DockerNetwork,
  EngineStatus,
  ImageList,
  LogLine,
  SettingsView,
  Users,
  Volume,
} from "./types";

const params = new URLSearchParams(location.search);
const engineOn = params.get("engine") !== "off";
const update = params.get("update")
  ? { version: "0.2.0", currentVersion: "0.1.0", notes: "Health status for containers.", canInstall: true }
  : null;
const listeners = new Map<string, Set<(payload: unknown) => void>>();

/** The project made by the old `docker-compose`. */
const LEGACY = "blog";

function container(
  name: string,
  image: string,
  running: boolean,
  project: string | null,
  ports: number[][] = [],
): Container {
  return {
    id: `id-${name}`,
    name,
    image,
    imageId: `sha256:${image}`,
    state: running ? "running" : "exited",
    status: running ? "Up 3 hours" : "Exited (0) 2 hours ago",
    running,
    ports: ports.map(([pub, priv]) => ({ public: pub, private: priv, ip: "0.0.0.0", protocol: "tcp" })),
    project,
    service: project ? name.replace(`${project}-`, "").replace(/-\d+$/, "") : null,
    legacyCompose: project === LEGACY,
    unused: !project && !running,
    created: 0,
  };
}

function list(): ContainerList {
  if (!engineOn) return { groups: [], running: 0, total: 0 };
  const groups = [
    {
      project: "shop",
      containers: [
        container("shop-app-1", "shop:local", true, "shop", [[8080, 80], [9003, 9003]]),
        container("shop-db-1", "postgres:16", true, "shop", [[5432, 5432]]),
      ],
    },
    {
      project: "crm",
      containers: [
        container("crm-nginx-1", "nginx:1.27-alpine", true, "crm", [[8000, 80]]),
        container("crm-queue-1", "crm-php:dev", false, "crm"),
        container("crm-scheduler-1", "crm-php:dev", false, "crm"),
        container("crm-soketi-1", "quay.io/soketi/soketi:1.6.1-16-debian", false, "crm", [[6001, 6001]]),
      ],
    },
    {
      project: LEGACY,
      containers: [
        container("blog_db_1", "mysql:5.7", true, LEGACY, [[3307, 3306]]),
        container("blog_web_1", "php:7.4-apache", true, LEGACY, [[8090, 80]]),
      ],
    },
    {
      project: null,
      containers: [
        container("gallant_morse", "alpine:3.20", false, null),
        container("mailpit", "axllent/mailpit", true, null, [[8025, 8025]]),
        container("test-redis", "redis:7-alpine", false, null),
      ],
    },
  ].map((g) => ({ ...g, legacyCompose: g.project === LEGACY, running: g.containers.filter((c) => c.running).length }));
  const all = groups.flatMap((g) => g.containers);
  return { groups, running: all.filter((c) => c.running).length, total: all.length };
}

/** Mock containers are named "<project>-<service>-<n>" (or with "_"); others are standalone. */
function users(usedBy: string[]): Users {
  const compose = /[-_]\d+$/;
  return {
    usedBy,
    projects: [...new Set(usedBy.filter((c) => compose.test(c)).map((c) => c.split(/[-_]/)[0]))].sort(),
    standalone: usedBy.some((c) => !compose.test(c)),
  };
}

const volumeRows: [string, number, string[], boolean?][] = [
  ["blog_db_data", 512e6, ["blog_db_1"]],
  ["crm_storage", 240e6, ["crm-queue-1", "crm-scheduler-1"]],
  ["mailpit-data", 6e6, ["mailpit"]],
  ["pgdata-old", 1.4e9, []],
  ["shop_db-data", 386e6, ["shop-db-1"]],
  ["shop_uploads", 1.1e9, ["shop-app-1"]],
  ["3f9c1e7ab2d04c58e6f13f9c1e7ab2d04c58e6f13f9c1e7ab2d04c58e6f1a0b1", 92e6, [], true],
];

function volumeList(): Volume[] {
  if (!engineOn) return [];
  return volumeRows.map(([name, , usedBy, anonymous = false]) => ({ name, driver: "local", anonymous, ...users(usedBy) }));
}

function networkList(): DockerNetwork[] {
  if (!engineOn) return [];
  const rows: [string, string, string | null, string[], boolean?][] = [
    ["blog_default", "bridge", "172.20.0.0/16", ["blog_db_1", "blog_web_1"]],
    ["bridge", "bridge", "172.17.0.0/16", ["mailpit"], true],
    ["crm_default", "bridge", "172.19.0.0/16", ["crm-nginx-1", "crm-queue-1", "crm-scheduler-1", "crm-soketi-1"]],
    ["host", "host", null, [], true],
    ["none", "null", null, [], true],
    ["old-project_default", "bridge", "172.22.0.0/16", []],
    ["proxy", "bridge", "172.21.0.0/16", ["crm-nginx-1", "shop-app-1"]],
    ["shop_default", "bridge", "172.18.0.0/16", ["shop-app-1", "shop-db-1"]],
  ];
  return rows.map(([name, driver, subnet, usedBy, system = false]) => ({ id: name, name, driver, subnet, system, ...users(usedBy) }));
}

function diskUsage(): DiskUsage {
  const sum = (rows: typeof volumeRows) => rows.reduce((total, [, size]) => total + size, 0);
  const unused = volumeRows.filter(([, , usedBy]) => usedBy.length === 0);
  const l = imageList();
  return {
    images: { count: l.images.length, size: l.totalSize, unused: l.unused, reclaimable: l.unusedSize },
    volumes: { count: volumeRows.length, size: sum(volumeRows), unused: unused.length, reclaimable: sum(unused) },
    containers: { count: list().total, size: 128e6, unused: 2, reclaimable: 12e6 },
    buildCache: { count: 38, size: 2.9e9, unused: 26, reclaimable: 2.1e9 },
    volumeSizes: Object.fromEntries(volumeRows.map(([name, size]) => [name, size])),
  };
}

function imageList(): ImageList {
  if (!engineOn) return { images: [], totalSize: 0, unused: 0, unusedSize: 0 };
  const rows: [string | null, number, string[]][] = [
    ["shop:local", 1.2e9, ["shop-app-1"]],
    ["crm-php:dev", 842e6, ["crm-queue-1", "crm-scheduler-1", "crm-worker-1"]],
    ["postgres:16", 431e6, ["shop-db-1", "crm-db-1"]],
    ["quay.io/soketi/soketi:1.6.1-16-debian", 310e6, ["crm-soketi-1"]],
    ["nginx:1.27-alpine", 48e6, ["crm-nginx-1"]],
    ["axllent/mailpit", 24e6, ["mailpit"]],
    ["mysql:5.7", 501e6, ["blog_db_1"]],
    ["php:7.4-apache", 453e6, ["blog_web_1"]],
    ["redis:7-alpine", 41e6, ["test-redis"]],
    ["alpine:3.20", 8e6, ["gallant_morse"]],
    ["node:20-alpine", 135e6, []],
    [null, 612e6, []],
  ];
  const images = rows.map(([name, size, usedBy], i) => ({
    id: `sha256:${i}`,
    name,
    tags: name ? [name] : [],
    size,
    created: 0,
    ...users(usedBy),
    dangling: !name,
  }));
  const unused = images.filter((i) => i.usedBy.length === 0);
  return {
    images,
    totalSize: images.reduce((s, i) => s + i.size, 0),
    unused: unused.length,
    unusedSize: unused.reduce((s, i) => s + i.size, 0),
  };
}

const status: EngineStatus = engineOn
  ? {
      state: "running",
      version: "27.3.1",
      socket: "~/.colima/default/docker.sock",
      provider: { id: "colima", name: "Colima" },
      error: null,
    }
  : { state: "stopped", version: null, socket: null, provider: { id: "colima", name: "Colima" }, error: null };

const settingsView: SettingsView = {
  settings: {
    language: "system",
    launchAtLogin: true,
    showRunningCount: true,
    notifyOnCrash: false,
    checkUpdates: true,
    shortcut: "CommandOrControl+Alt+D",
    terminal: "terminal",
    shell: "auto",
    provider: null,
    commands: {},
  },
  terminals: [
    { id: "terminal", name: "Terminal.app" },
    { id: "iterm", name: "iTerm2" },
    { id: "ghostty", name: "Ghostty" },
    { id: "warp", name: "Warp" },
  ],
  providers: [
    provider("colima", "Colima", "~/.colima/default/docker.sock", true, "colima start", "colima stop"),
    provider("orbstack", "OrbStack", "~/.orbstack/run/docker.sock", false, "orbctl start", "orbctl stop"),
    provider("docker-desktop", "Docker Desktop", "~/.docker/run/docker.sock", false, "open -a Docker", `osascript -e 'quit app "Docker"'`),
  ],
  dockerHost: null,
  connectedHost: engineOn ? "unix://~/.colima/default/docker.sock" : null,
};

function provider(id: string, name: string, socket: string, installed: boolean, start: string, stop: string) {
  return { id, name, host: `unix://${socket}`, socket, installed, defaultStart: start, defaultStop: stop, start, stop };
}

const logSample: [string, number, string][] = [
  ["14:31:52.118", 0, "GET /api/orders?page=2 200 41ms"],
  ["14:31:52.340", 0, "GET /api/customers/1842 200 18ms"],
  ["14:31:53.007", 1, "checkpoint starting: time"],
  ["14:31:53.911", 0, "WARN slow query (412 ms): select * from orders where status = ?"],
  ["14:31:54.502", 0, "POST /api/orders 201 87ms"],
  ["14:31:55.020", 0, 'ERROR SQLSTATE[23505]: duplicate key value violates unique constraint "orders_ref_unique"'],
  ["14:31:55.021", 0, "ERROR   at app/Services/OrderService.php:118"],
  ["14:31:56.774", 0, "GET /health 200 2ms"],
  ["14:31:58.001", 1, "checkpoint complete: wrote 12 buffers (0.1%)"],
  ["14:32:04.012", 0, "WARN queue delay: 38 jobs waiting in the mail queue"],
  ["14:32:11.090", 1, "connection received: host=172.18.0.3 port=51022"],
];

export function mockCall(command: string, args: Record<string, unknown> = {}): unknown {
  switch (command) {
    case "app_info_get":
      return { locale: null, locales: ["en", "tr"], platform: "macos", version: "0.1.0", glass: false };
    case "engine_status":
      return status;
    case "containers_list":
      return list();
    case "images_list":
      return imageList();
    case "volumes_list":
      return volumeList();
    case "networks_list":
      return networkList();
    case "disk_usage":
      return diskUsage();
    case "images_prune":
    case "containers_prune":
    case "build_cache_prune":
      return { count: 2, size: 12e6, atLeast: false };
    case "volumes_prune":
    case "networks_prune":
      return 2;
    case "images_prune_preview": {
      const l = imageList();
      return { count: l.unused, size: l.unusedSize, atLeast: false };
    }
    case "container_detail": {
      const c = list().groups.flatMap((g) => g.containers).find((x) => x.id === args.id);
      setTimeout(() => emit("container:stats", { id: args.id, cpu: 2.4, memoryUsed: 312 * 1024 ** 2, memoryLimit: 2 * 1024 ** 3 }), 50);
      return {
        id: c?.id,
        name: c?.name,
        image: c?.image,
        running: c?.running,
        startedAt: new Date(Date.now() - (3 * 60 + 12) * 60_000).toISOString(),
        ports: c?.ports ?? [],
        networks: [{ name: "shop_default", ip: "172.18.0.3" }],
        composeFile: "~/Projects/shop/compose.yaml",
        domains: c?.name === "shop-app-1" ? ["http://shop.localhost"] : [],
      };
    }
    case "settings_get":
      return settingsView;
    case "update_status":
    case "update_check":
      return update;
    case "update_install":
      [0.2, 0.6, 1].forEach((share, i) =>
        setTimeout(() => emit("update:progress", { downloaded: share * 9e6, total: 9e6 }), 400 * (i + 1)),
      );
      return new Promise(() => {});
    case "settings_save":
      return args.settings;
    case "logs_subscribe":
      setTimeout(() => {
        const lines: LogLine[] = logSample.map(([time, source, text]) => ({
          source,
          time: `2026-12-17T${time}Z`,
          text,
          level: text.startsWith("ERROR") ? "error" : text.startsWith("WARN") ? "warn" : "info",
        }));
        emit("logs:lines", lines);
      }, 50);
      return {
        title: "shop",
        sources: [
          { id: "id-shop-app-1", name: "shop-app-1", label: "app" },
          { id: "id-shop-db-1", name: "shop-db-1", label: "db" },
        ],
        focus: null,
      };
    default:
      return undefined;
  }
}

function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((handler) => handler(payload));
}

export function mockListen(event: string, handler: (payload: unknown) => void): () => void {
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event)!.add(handler);
  return () => listeners.get(event)?.delete(handler);
}
