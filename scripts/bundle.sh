#!/usr/bin/env bash
# Builds target/bundle/Tracklet.app (release binary, Info.plist, icon, signature), and beside it
# tracklet.dSYM, the debug information of that binary, which never goes in the app (ADR 0034).
# `--install` also copies it to ~/Applications. Never launches or registers the app.
# `--compile` stops after the Rust build: the only part that runs the dependencies' code.
# See docs/adr/0018-macos-bundle.md and docs/mac-release.md.
#
# Without settings the app is ad-hoc signed, for this Mac, and never updates itself.
#   TRACKLET_SIGN_IDENTITY   a "Developer ID Application" identity: sign for other Macs
#                            (hardened runtime, timestamp) and put in the updater
#   TRACKLET_SPARKLE=1       put the updater in an ad-hoc build too, to try updates
#   TRACKLET_BUILD_NUMBER    what updates are compared by (default: the time of the commit)
#   TRACKLET_FEED_URL        another update feed, to try updates
#   TRACKLET_PREBUILT=1      do not compile: bundle the binary and dSYM already in
#                            target/desktop-release (the release workflow's signing job)
#   TRACKLET_SENTRY_DSN, TRACKLET_SENTRY_RELEASE, TRACKLET_SENTRY_ENVIRONMENT
#                            crash reports, built in (docs/sentry.md; the release workflow's)
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(uname)" = Darwin ] || { echo "the app bundle is macOS only"; exit 1; }
id=dev.tracklet.desktop
target=${CARGO_TARGET_DIR:-target}
app=$target/bundle/Tracklet.app
identity=${TRACKLET_SIGN_IDENTITY:-}
sparkle=${TRACKLET_SPARKLE:-}
[ -z "$identity" ] || sparkle=1
[ -z "$sparkle" ] || scripts/fetch_sparkle.sh

if [ -n "${TRACKLET_PREBUILT:-}" ]; then
  [ -x "$target/desktop-release/tracklet" ] && [ -d "$target/desktop-release/tracklet.dSYM" ] ||
    { echo "TRACKLET_PREBUILT: no binary and dSYM in $target/desktop-release"; exit 1; }
else
  cargo build --profile desktop-release -p desktop
fi
[ "${1:-}" != "--compile" ] || exit 0
version=$(sed -n '/^\[workspace\.package\]/,/^\[workspace\.dependencies\]/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "no workspace version in Cargo.toml"; exit 1; }
build=${TRACKLET_BUILD_NUMBER:-$(git log -1 --format=%ct)}
case $build in
  '' | *[!0-9]*) echo "the build number must be digits, not '$build'"; exit 1 ;;
esac

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/desktop-release/tracklet" "$app/Contents/MacOS/tracklet"
rm -rf "$target/bundle/tracklet.dSYM"
ditto "$target/desktop-release/tracklet.dSYM" "$target/bundle/tracklet.dSYM"
cp packaging/macos/Tracklet.icns "$app/Contents/Resources/Tracklet.icns"
# Licences of what we ship that ask for a copy: ours, the faces, the icons, the libraries.
licences=$app/Contents/Resources/licenses
cp -R packaging/licenses "$licences"
cp LICENSE "$licences/tracklet-LICENSE.txt"
cp assets/fonts/*-OFL.txt "$licences/"
cp assets/icons/lucide/LICENSE "$licences/lucide-LICENSE.txt"
python3 -I scripts/rust_licences.py desktop "$(rustc -vV | sed -n 's/^host: //p')" \
  "$licences/rust-libraries.txt"
plist=$app/Contents/Info.plist
sed -e "s/__VERSION__/$version/g" -e "s/__BUILD__/$build/g" packaging/macos/Info.plist >"$plist"
[ -z "${TRACKLET_FEED_URL:-}" ] || plutil -replace SUFeedURL -string "$TRACKLET_FEED_URL" "$plist"
printf 'APPL????' > "$app/Contents/PkgInfo"
plutil -lint "$plist"

if [ -n "$identity" ]; then
  sign() { codesign --force --options runtime --timestamp --sign "$identity" "$@"; }
else
  sign() { codesign --force --sign - "$@"; }
fi
if [ -n "$sparkle" ]; then
  framework=$app/Contents/Frameworks/Sparkle.framework
  mkdir -p "$app/Contents/Frameworks"
  ditto packaging/macos/vendor/Sparkle.framework "$framework"
  cp packaging/macos/vendor/Sparkle-LICENSE "$app/Contents/Resources/licenses/sparkle-LICENSE.txt"
  # The services a sandboxed app needs to update; this one is not sandboxed.
  rm -rf "$framework/Versions/B/XPCServices" "$framework/XPCServices"
  # Inside out: what the framework holds, the framework, then the app.
  sign "$framework/Versions/B/Autoupdate"
  sign "$framework/Versions/B/Updater.app"
  sign "$framework"
fi
sign --identifier "$id" "$app"
codesign --verify --deep --strict --verbose=2 "$app"
echo "built $app ($version, build $build)"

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
