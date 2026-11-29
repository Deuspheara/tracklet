#!/usr/bin/env bash
# Regenerates packaging/macos/Tracklet.icns from packaging/macos/icon.svg (needs rsvg-convert).
# The .icns is committed, so building the bundle needs no extra tool.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v rsvg-convert >/dev/null || { echo "rsvg-convert not found (brew install librsvg)"; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
set_dir=$work/Tracklet.iconset
mkdir "$set_dir"
for size in 16 32 128 256 512; do
  rsvg-convert -w $size -h $size packaging/macos/icon.svg -o "$set_dir/icon_${size}x${size}.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) packaging/macos/icon.svg -o "$set_dir/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$set_dir" -o packaging/macos/Tracklet.icns
echo "wrote packaging/macos/Tracklet.icns"
