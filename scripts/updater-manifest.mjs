#!/usr/bin/env node
// Writes latest.json, the file the in-app updater reads, from the signed release
// files in a folder. Each package type gets its own entry, so a copy installed from
// a .deb updates from the .deb and one installed from the MSI updates from the MSI.
//
// Usage: updater-manifest.mjs <folder> <tag> <owner/repo> [notes-file]
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [dir, tag, repo, notesFile] = process.argv.slice(2);
if (!dir || !tag || !repo) {
  console.error("Usage: updater-manifest.mjs <folder> <tag> <owner/repo> [notes-file]");
  process.exit(1);
}

// File name pattern → updater targets ({os}-{arch}-{installer}). The macOS app is
// universal, so both architectures share it.
const kinds = [
  [/\.app\.tar\.gz$/, ["darwin-aarch64-app", "darwin-x86_64-app"]],
  [/-setup\.exe$/, ["windows-x86_64-nsis"]],
  [/\.msi$/, ["windows-x86_64-msi"]],
  [/\.deb$/, ["linux-x86_64-deb"]],
  [/\.rpm$/, ["linux-x86_64-rpm"]],
  [/\.AppImage$/, ["linux-x86_64-appimage"]],
];

const platforms = {};
for (const file of readdirSync(dir)) {
  const kind = kinds.find(([pattern]) => pattern.test(file));
  if (!kind) continue;
  const sigPath = join(dir, `${file}.sig`);
  if (!existsSync(sigPath)) {
    console.error(`${file} has no signature (${file}.sig); sign it before writing the manifest.`);
    process.exit(1);
  }
  const entry = {
    signature: readFileSync(sigPath, "utf8").trim(),
    url: `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(file)}`,
  };
  for (const target of kind[1]) {
    if (platforms[target]) {
      console.error(`Two files for ${target}: ${platforms[target].url} and ${file}`);
      process.exit(1);
    }
    platforms[target] = entry;
  }
}

const missing = kinds.flatMap(([, targets]) => targets).filter((target) => !platforms[target]);
if (missing.length) {
  console.error(`No release file for: ${missing.join(", ")}`);
  process.exit(1);
}

const notes = notesFile ? readFileSync(notesFile, "utf8").trim() : "";
const manifest = {
  version: tag.replace(/^v/, ""),
  notes,
  pub_date: new Date().toISOString(),
  platforms,
};
writeFileSync(join(dir, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`latest.json: ${Object.keys(platforms).join(", ")}`);
