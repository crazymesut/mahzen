import type { Container, Port } from "./types";

/**
 * Ports that speak something other than HTTP: databases, caches, brokers, mail,
 * debuggers. These get no "open in browser" action.
 */
const NON_HTTP = new Set([
  21, 22, 23, 25, 53, 110, 143, 389, 465, 587, 636, 993, 995, 1433, 1521, 1883, 2181, 2375, 2376,
  3306, 3307, 4222, 5432, 5433, 5672, 6379, 6380, 7687, 9003, 9042, 9092, 11211, 26257, 27017,
  27018, 50000,
]);

export function isHttp(port: Port): boolean {
  return port.protocol === "tcp" && !NON_HTTP.has(port.private) && !NON_HTTP.has(port.public ?? 0);
}

/** Ports reachable from the host. */
export function published(ports: Port[]): Port[] {
  return ports.filter((port) => port.public !== null);
}

export function address(port: Port): string {
  return `localhost:${port.public}`;
}

const TLS_PORTS = new Set([443, 8443]);

export function url(port: Port): string {
  const tls = TLS_PORTS.has(port.private) || TLS_PORTS.has(port.public ?? 0);
  return `${tls ? "https" : "http"}://${address(port)}`;
}

/** Does the container match a search for a name, an image or a port number? */
export function matches(container: Container, query: string): boolean {
  const q = query.trim().toLowerCase().replace(/^:/, "");
  if (!q) return true;
  return (
    container.name.toLowerCase().includes(q) ||
    container.image.toLowerCase().includes(q) ||
    (container.project ?? "").toLowerCase().includes(q) ||
    container.ports.some((p) => String(p.public ?? "") === q || String(p.private) === q)
  );
}
