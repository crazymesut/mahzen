/** The questions asked before something is removed or stopped, and what "yes" does. */
import { formatNumber, formatSize, t, tn } from "../lib/i18n.svelte";
import { app, containers, disk, errorMessage, images, networks, volumes } from "../lib/ipc";
import type { Container, DiskUsage, DockerNetwork, Image, PruneSummary, Volume } from "../lib/types";
import { store } from "./store.svelte";

function pruned(result: PruneSummary) {
  store.show({
    kind: "info",
    text: t("notice.pruned", { count: formatNumber(result.count), size: formatSize(result.size) }),
  });
}

function removed(count: number) {
  store.show({ kind: "info", text: t("notice.removed", { count: formatNumber(count) }) });
}

export function askQuit() {
  store.dialog = {
    title: t("confirm.quit.title"),
    text: t("confirm.quit.text"),
    ok: t("confirm.quit.ok"),
    run: () => app.quit(),
  };
}

export function askStopAll() {
  store.dialog = {
    title: t("confirm.stopAll.title"),
    text: tn("confirm.stopAll.text", store.list.running),
    ok: t("confirm.stopAll.ok"),
    run: () => store.run(["\u0000all"], () => containers.stopAll()),
  };
}

export function askRemoveContainer(container: Container) {
  store.dialog = {
    title: t("confirm.remove.title", { name: container.name }),
    text: t("confirm.removeContainer.text"),
    ok: t("confirm.remove.ok"),
    run: () => store.run([container.id], () => containers.remove(container.id)),
  };
}

export function askPruneContainers(count: number) {
  store.dialog = {
    title: t("confirm.pruneContainers.title"),
    text: tn("confirm.pruneContainers.text", count),
    ok: t("confirm.prune.ok"),
    run: () => store.run([], async () => pruned(await containers.prune())),
  };
}

export function askRemoveImage(image: Image) {
  store.dialog = {
    title: t("confirm.remove.title", { name: image.name ?? "<none>:<none>" }),
    text: t("confirm.removeImage.text", { size: formatSize(image.size) }),
    ok: t("confirm.remove.ok"),
    run: () => store.run([image.id], () => images.remove(image.id)),
  };
}

export async function askPruneImages() {
  try {
    const summary = await images.prunePreview();
    if (summary.count === 0) {
      store.show({ kind: "info", text: t("confirm.prune.none") });
      return;
    }
    store.dialog = {
      title: t("confirm.prune.title"),
      text: tn(summary.atLeast ? "confirm.prune.textAtLeast" : "confirm.prune.text", summary.count, {
        size: formatSize(summary.size),
      }),
      ok: t("confirm.prune.ok"),
      run: () => store.run([], async () => pruned(await images.prune())),
    };
  } catch (error) {
    store.show({ kind: "error", text: errorMessage(error) });
  }
}

export function askRemoveVolume(volume: Volume) {
  store.dialog = {
    title: t("confirm.remove.title", { name: volume.name }),
    text: t("confirm.removeVolume.text"),
    ok: t("confirm.remove.ok"),
    run: () => store.run([volume.name], () => volumes.remove(volume.name)),
  };
}

/** Only the volumes counted in the question are removed, never one that became unused since. */
export function askPruneVolumes() {
  const names = store.volumes.filter((v) => v.usedBy.length === 0).map((v) => v.name);
  if (names.length === 0) return;
  store.dialog = {
    title: t("confirm.pruneVolumes.title"),
    text: tn("confirm.pruneVolumes.text", names.length),
    ok: t("confirm.pruneVolumes.ok"),
    run: () => store.run([], async () => removed(await volumes.prune(names))),
  };
}

export function askRemoveNetwork(network: DockerNetwork) {
  store.dialog = {
    title: t("confirm.remove.title", { name: network.name }),
    text: t("confirm.removeNetwork.text"),
    ok: t("confirm.remove.ok"),
    run: () => store.run([network.id], () => networks.remove(network.id)),
  };
}

export function askPruneNetworks(count: number) {
  store.dialog = {
    title: t("confirm.pruneNetworks.title"),
    text: tn("confirm.pruneNetworks.text", count),
    ok: t("confirm.prune.ok"),
    run: () => store.run([], async () => removed(await networks.prune())),
  };
}

export function askPruneBuildCache(size: number) {
  store.dialog = {
    title: t("confirm.pruneBuild.title"),
    text: t("confirm.pruneBuild.text", { size: formatSize(size) }),
    ok: t("confirm.prune.ok"),
    run: () => store.run([], cleanBuildCache),
  };
}

/** The build cache sends no event when it shrinks, so the usage is marked old here. */
async function cleanBuildCache() {
  pruned(await disk.pruneBuildCache());
  store.diskStale = true;
}

/** Space the safe cleanup frees: everything unused except volumes, which hold data. */
export function safeSize(usage: DiskUsage): number {
  return usage.images.reclaimable + usage.containers.reclaimable + usage.buildCache.reclaimable;
}

export function askSafeClean(usage: DiskUsage) {
  store.dialog = {
    title: t("confirm.safeClean.title"),
    text: t("confirm.safeClean.text", {
      images: formatNumber(usage.images.unused),
      containers: formatNumber(usage.containers.unused),
      size: formatSize(safeSize(usage)),
    }),
    ok: t("confirm.prune.ok"),
    run: () =>
      store.run([], async () => {
        // Images first: the images of the containers removed next were not in the question.
        const results = [await images.prune(), await containers.prune(), await disk.pruneBuildCache()];
        store.diskStale = true;
        store.show({
          kind: "info",
          text: t("notice.freed", { size: formatSize(results.reduce((sum, r) => sum + r.size, 0)) }),
        });
      }),
  };
}
