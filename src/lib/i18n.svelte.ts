/**
 * Translations and locale-aware formatting. The texts live in `src/locales/*.json`,
 * shared with the Rust core. `t()` reads the reactive locale, so markup that calls
 * it re-renders when the language changes.
 */
import en from "../locales/en.json";
import tr from "../locales/tr.json";
import type { Locale } from "./types";

const tables: Record<Locale, Record<string, string>> = { en, tr };

export const LOCALES: Locale[] = ["en", "tr"];

/** Picks a supported locale from a BCP 47 tag such as `tr-TR`, defaulting to English. */
export function localeFromTag(tag: string | undefined): Locale {
  const language = (tag ?? "").split(/[-_.]/)[0].toLowerCase();
  return (LOCALES as string[]).includes(language) ? (language as Locale) : "en";
}

const state = $state<{ locale: Locale }>({ locale: localeFromTag(navigator.language) });

export function getLocale(): Locale {
  return state.locale;
}

export function setLocale(locale: Locale) {
  state.locale = locale;
  document.documentElement.lang = locale;
}

type Args = Record<string, string | number>;

function fill(template: string, args: Args): string {
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in args ? String(args[name]) : match,
  );
}

/** Translates `key` and fills `{placeholders}`. Unknown keys stay visible as is. */
export function t(key: string, args: Args = {}): string {
  const template = tables[state.locale][key] ?? tables.en[key] ?? key;
  return fill(template, args);
}

/** Like `t`, choosing `key.one` or `key.other` by `count` (also passed as `{count}`). */
export function tn(key: string, count: number, args: Args = {}): string {
  const rule = new Intl.PluralRules(state.locale).select(count);
  const variant = rule === "one" ? "one" : "other";
  return t(`${key}.${variant}`, { count: formatNumber(count), ...args });
}

export function formatNumber(value: number, fractionDigits = 0): string {
  return new Intl.NumberFormat(state.locale, {
    minimumFractionDigits: fractionDigits,
    maximumFractionDigits: fractionDigits,
  }).format(value);
}

/** Disk sizes in decimal units, as Docker reports them: 842 MB, 1.2 GB. */
export function formatSize(bytes: number): string {
  return formatUnits(bytes, 1000);
}

/** Memory in binary units, as `docker stats` reports it. */
export function formatMemory(bytes: number): string {
  return formatUnits(bytes, 1024);
}

function formatUnits(bytes: number, base: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= base && unit < units.length - 1) {
    value /= base;
    unit += 1;
  }
  // One decimal for GB and up, whole numbers below: "1,2 GB", "842 MB".
  const digits = unit >= 3 && value < 100 ? 1 : 0;
  const rounded = Number(value.toFixed(digits));
  const shown = Number.isInteger(rounded) ? formatNumber(rounded) : formatNumber(rounded, digits);
  return `${shown} ${units[unit]}`;
}

/** CPU use: "%2,4" in Turkish, "2.4%" in English. */
export function formatPercent(percent: number): string {
  return new Intl.NumberFormat(state.locale, {
    style: "percent",
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(percent / 100);
}

/** Short running time: "3 h 12 min", "2 d 4 h". */
export function formatDuration(milliseconds: number): string {
  const seconds = Math.max(0, Math.floor(milliseconds / 1000));
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  const days = Math.floor(hours / 24);
  if (days > 0) return t("duration.days", { d: days, h: hours % 24 });
  if (hours > 0) return t("duration.hours", { h: hours, m: minutes % 60 });
  if (minutes > 0) return t("duration.minutes", { m: minutes });
  return t("duration.seconds", { s: seconds });
}

/** Display name of a locale in its own language. */
export function languageName(locale: Locale): string {
  return tables[locale][`language.${locale}`] ?? locale;
}
