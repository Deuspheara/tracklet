#!/usr/bin/env bash
# Builds target/bundle/Tracklet.app (release binary, Info.plist, icon, ad-hoc signature).
# `--install` also copies it to ~/Applications. Never launches or registers the app.
# See docs/adr/0018-macos-bundle.md.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(uname)" = Darwin ] || { echo "the app bundle is macOS only"; exit 1; }
id=dev.tracklet.desktop
target=${CARGO_TARGET_DIR:-target}
app=$target/bundle/Tracklet.app

cargo build --release -p desktop
version=$(sed -n '/^\[workspace\.package\]/,/^\[workspace\.dependencies\]/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "no workspace version in Cargo.toml"; exit 1; }

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/tracklet" "$app/Contents/MacOS/tracklet"
cp packaging/macos/Tracklet.icns "$app/Contents/Resources/Tracklet.icns"
# Licences of code we ship that ask for a copy.
cp -R packaging/licenses "$app/Contents/Resources/licenses"
sed "s/__VERSION__/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - --identifier "$id" "$app"
codesign --verify --strict --verbose=2 "$app"
echo "built $app ($version)"

if [ "${1:-}" = "--install" ]; then
  dest=$HOME/Applications/Tracklet.app
  if [ -e "$dest" ]; then
    found=$(plutil -extract CFBundleIdentifier raw "$dest/Contents/Info.plist" 2>/dev/null || true)
    [ "$found" = "$id" ] || { echo "$dest is another application; not replacing it"; exit 1; }
    rm -rf "$dest"
  fi
  mkdir -p "$HOME/Applications"
  ditto "$app" "$dest"
  echo "installed $dest"
fi
