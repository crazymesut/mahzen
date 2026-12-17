#!/usr/bin/env bash
# Pins the Homebrew cask to one release: sets its version and the sha256 of the macOS zip.
# Usage: scripts/update-cask.sh <cask file> <version> <zip file>
set -euo pipefail
cask=$1 version=$2 zip=$3

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$ ]]; then
  echo "Not a version: $version" >&2
  exit 1
fi
if command -v sha256sum >/dev/null; then
  sha=$(sha256sum "$zip" | cut -d' ' -f1)
else
  sha=$(shasum -a 256 "$zip" | cut -d' ' -f1)
fi

# Exactly one version line and one sha256 line, or the cask is not what this script expects.
for key in version sha256; do
  if [[ $(grep -cE "^  $key \"[^\"]*\"$" "$cask") != 1 ]]; then
    echo "$cask has no single '$key \"…\"' line" >&2
    exit 1
  fi
done

tmp=$(mktemp)
sed -E \
  -e "s/^  version \"[^\"]*\"$/  version \"$version\"/" \
  -e "s/^  sha256 \"[^\"]*\"$/  sha256 \"$sha\"/" \
  "$cask" > "$tmp"
cat "$tmp" > "$cask"
rm -f "$tmp"
echo "Cask set to $version ($sha)"
