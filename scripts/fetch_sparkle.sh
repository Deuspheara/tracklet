#!/bin/sh
# Download the pinned Sparkle release, which updates the Mac app, into packaging/macos/vendor/
# (not committed): Sparkle.framework, which scripts/bundle.sh puts in the app, and sparkle-bin/
# with generate_keys and sign_update. Prints nothing new when that version is already there.
set -eu
cd "$(dirname "$0")/.."

version=2.10.1
sha256=1a856d2a9edb8e628de88121d7be04cf0e2167f8641650b78fca00b14244cf27
vendor=packaging/macos/vendor

if [ -f "$vendor/.sparkle-version" ] && [ "$(cat "$vendor/.sparkle-version")" = "$version" ] &&
    [ -d "$vendor/Sparkle.framework" ] && [ -x "$vendor/sparkle-bin/sign_update" ]; then
    echo "Sparkle $version is in $vendor"
    exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -o "$tmp/sparkle.tar.xz" \
    "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz"
echo "$sha256  $tmp/sparkle.tar.xz" | shasum -a 256 -c - >/dev/null ||
    { echo "the Sparkle download does not match its checksum" >&2; exit 1; }
mkdir "$tmp/x"
tar -xf "$tmp/sparkle.tar.xz" -C "$tmp/x"

mkdir -p "$vendor"
rm -rf "$vendor/Sparkle.framework" "$vendor/sparkle-bin"
cp -R "$tmp/x/Sparkle.framework" "$vendor/"
cp -R "$tmp/x/bin" "$vendor/sparkle-bin"
cp "$tmp/x/LICENSE" "$vendor/Sparkle-LICENSE"
echo "$version" >"$vendor/.sparkle-version"
echo "Sparkle $version is in $vendor"
