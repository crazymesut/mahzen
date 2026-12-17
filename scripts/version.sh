#!/usr/bin/env bash
# Prints the app version: the tag name without its leading "v" on a tag build,
# otherwise the version in src-tauri/tauri.conf.json.
set -euo pipefail
if [[ "${GITHUB_REF_TYPE:-}" == "tag" && "${GITHUB_REF_NAME:-}" == v* ]]; then
  echo "${GITHUB_REF_NAME#v}"
else
  node -p "require('./src-tauri/tauri.conf.json').version"
fi
