#!/usr/bin/env bash
# Downloads the fonts listed in fonts.json into fonts/ (gitignored) and checks their hashes.
# `nix build` fetches the same files itself; this is for `cargo run`.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/.*"version": "\(.*\)".*/\1/p' fonts.json)
mkdir -p fonts
sed -n 's/.*"\(Lievre[^"]*\.ttf\)": "sha256-\([^"]*\)".*/\1 \2/p' fonts.json | while read -r name hash; do
  sum() { openssl dgst -sha256 -binary "$1" | base64; }
  if [ -f "fonts/$name" ] && [ "$(sum "fonts/$name")" = "$hash" ]; then
    continue
  fi
  # Missing, half-downloaded or from another version: fetch again into a temporary file.
  curl -sSLfo "fonts/$name.part" "https://github.com/shiroinock/lievre-fonts/releases/download/$version/$name"
  if [ "$(sum "fonts/$name.part")" != "$hash" ]; then
    rm -f "fonts/$name.part"
    echo "fonts/$name のハッシュが fonts.json と違う（取り直しても合わない）" >&2
    exit 1
  fi
  mv "fonts/$name.part" "fonts/$name"
done
echo "fonts/ に書体をそろえた"
