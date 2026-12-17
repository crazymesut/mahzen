import { mount, type Component } from "svelte";
import { localeFromTag, setLocale } from "./lib/i18n.svelte";
import { app, events, windowLabel } from "./lib/ipc";
import "./styles/base.css";

const target = document.getElementById("app");
if (!target) throw new Error("index.html has no #app element.");

/** Every window loads this page; the window label decides which view it shows. */
async function view(label: string): Promise<Component> {
  if (label === "settings") return (await import("./settings/SettingsWindow.svelte")).default;
  if (label.startsWith("logs-")) return (await import("./logs/LogWindow.svelte")).default;
  return (await import("./panel/Panel.svelte")).default;
}

async function start() {
  const label = windowLabel();
  const info = await app.info().catch(() => null);
  const preview = new URLSearchParams(location.search).get("lang");
  setLocale(localeFromTag(preview ?? info?.locale ?? navigator.language));
  void events.settingsChanged(({ locale }) => setLocale(locale));

  document.documentElement.dataset.view = label.replace(/-\d+$/, "");
  if (label === "panel" && info?.glass) document.documentElement.dataset.glass = "";

  mount(await view(label), { target: target! });
}

start().catch((error) => console.error("Mahzen UI failed to start:", error));
