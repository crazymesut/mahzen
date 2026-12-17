import { app, containers, logs } from "../lib/ipc";
import type { Container } from "../lib/types";
import { store } from "./store.svelte";

/** Compose containers open their project's log window on their own tab. */
export function openLogs(container: Container) {
  const target = container.project
    ? ({ kind: "group", project: container.project } as const)
    : ({ kind: "container", id: container.id } as const);
  return store.run([], () => logs.open(target, container.id));
}

export function openExec(container: Container) {
  return store.run([], () => containers.exec(container.id));
}

export function start(container: Container) {
  return store.run([container.id], () => containers.action(container.id, "start"));
}

export function stop(container: Container) {
  return store.run([container.id], () => containers.action(container.id, "stop"));
}

export function restart(container: Container) {
  return store.run([container.id], () => containers.action(container.id, "restart"));
}

export function openUrl(url: string) {
  return store.run([], () => app.openUrl(url));
}

export function copy(text: string) {
  return store.run([], () => app.copy(text));
}
