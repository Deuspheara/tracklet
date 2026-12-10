#!/usr/bin/env bash
# The Mac app other people download, and the update installed copies find (docs/mac-release.md).
#
#   scripts/mac_release.sh compile              the binary only, for a job that holds no keys
#   scripts/mac_release.sh build                signed and notarized: disk image, update, feed;
#                                               the debug information in mac-release-symbols/
#   scripts/mac_release.sh build --unnotarized  the same without Apple's notary, to try the build;
#                                               it cannot be published
#   scripts/mac_release.sh publish <ssh destination> [ssh options...]
#                                               copy what `build` made to a server of one's own
#   scripts/mac_release.sh feed [item.xml...]   print the update feed holding those entries
#
# Releases of the hosted app are built by .github/workflows/release.yml (docs/releases.md). A
# version like 0.2.0-beta.1 is an update on the beta channel.
#
# Settings come from the environment, or from ~/.tracklet/release.env:
#   TRACKLET_SIGN_IDENTITY   "Developer ID Application: <name> (<team>)"
#   TRACKLET_TEAM_ID         the team that must have signed
#   TRACKLET_NOTARY_PROFILE  the notarytool keychain profile (default: tracklet-notary)
#   TRACKLET_SPARKLE_KEY_FILE  the update key in a file, instead of the keychain's (CI)
#   TRACKLET_RELEASE_BASE_URL  where the feed says the update is (default: beside the feed)
#   TRACKLET_PREBUILT=1        `build` signs what `compile` made, and neither compiles nor runs it
set -euo pipefail
cd "$(dirname "$0")/.."

die() { echo "mac_release: $*" >&2; exit 1; }
usage() { sed -n '2,22p' "$0" >&2; exit 2; }

settings=${TRACKLET_RELEASE_ENV:-$HOME/.tracklet/release.env}
# shellcheck source=/dev/null
[ ! -f "$settings" ] || . "$settings"

out=${CARGO_TARGET_DIR:-target}/mac-release
# Apart from $out, which `publish` copies to the server whole: only Sentry gets these.
symbols=${CARGO_TARGET_DIR:-target}/mac-release-symbols
plist_feed=$(sed -n '/<key>SUFeedURL<\/key>/{n;s/.*<string>\(.*\)<\/string>.*/\1/p;}' packaging/macos/Info.plist)
[ -n "$plist_feed" ] || die "no SUFeedURL in packaging/macos/Info.plist"
feed_url=$plist_feed
base_url=${TRACKLET_RELEASE_BASE_URL:-${feed_url%/*}}

# The build number a feed (read from stdin) offers.
feed_build() { sed -n 's/.*<sparkle:version>\([0-9]*\)<\/sparkle:version>.*/\1/p' | head -n 1; }

# The feed around the entries in the files named.
feed() {
  cat <<XML
<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
<channel>
<title>Tracklet</title>
XML
  local item
  for item in "$@"; do
    cat "$item" || die "cannot read $item"
  done
  printf '</channel>\n</rss>\n'
}

notarize() {
  local file=$1 result
  echo "sending $(basename "$file") to Apple's notary (usually a few minutes)"
  result=$(xcrun notarytool submit "$file" --keychain-profile "$profile" --wait --timeout 30m 2>&1) ||
    { echo "$result" >&2; die "the notary did not answer"; }
  echo "$result"
  grep -q 'status: Accepted' <<<"$result" ||
    die "not accepted; see: xcrun notarytool log <id> --keychain-profile $profile"
}

# What is built into the binary: the same for `compile` and `build`.
build_settings() {
  local commit_time
  commit_time=$(git log -1 --format=%ct)
  TRACKLET_BUILD_NUMBER=${TRACKLET_BUILD_NUMBER:-$commit_time}
  export TRACKLET_BUILD_NUMBER
  export TRACKLET_DEFAULT_SERVER=${TRACKLET_DEFAULT_SERVER:-https://tracklet.tavren.app}
  export MACOSX_DEPLOYMENT_TARGET=12.0
  unset TRACKLET_FEED_URL
}

compile() {
  [ "$(uname -sm)" = "Darwin arm64" ] || die "releases are built on an Apple silicon Mac"
  build_settings
  unset TRACKLET_PREBUILT TRACKLET_SIGN_IDENTITY
  scripts/bundle.sh --compile
}

build() {
  local notary=1
  case ${1:-} in
    '') ;;
    --unnotarized) notary= ;;
    *) usage ;;
  esac
  [ "$(uname -sm)" = "Darwin arm64" ] || die "releases are built on an Apple silicon Mac"
  : "${TRACKLET_SIGN_IDENTITY:?the Developer ID Application identity, see docs/mac-release.md}"
  : "${TRACKLET_TEAM_ID:?the Apple team that signs}"
  profile=${TRACKLET_NOTARY_PROFILE:-tracklet-notary}
  if [ -n "$notary" ]; then
    # A published build must be a commit one can come back to.
    [ -z "$(git status --porcelain)" ] || die "there are changes that are not committed"
    xcrun notarytool history --keychain-profile "$profile" >/dev/null 2>&1 ||
      die "no notary access under the profile '$profile', see docs/mac-release.md"
  fi

  scripts/fetch_sparkle.sh
  local tools=packaging/macos/vendor/sparkle-bin
  local public in_plist
  local key=(--account tracklet)
  if [ -n "${TRACKLET_SPARKLE_KEY_FILE:-}" ]; then
    key=(--ed-key-file "$TRACKLET_SPARKLE_KEY_FILE")
    public=$(swift scripts/ed25519_public.swift "$TRACKLET_SPARKLE_KEY_FILE") ||
      die "cannot read the update key in $TRACKLET_SPARKLE_KEY_FILE"
  else
    public=$("$tools/generate_keys" --account tracklet -p) ||
      die "no update signing key in the keychain, see docs/mac-release.md"
  fi
  in_plist=$(plutil -extract SUPublicEDKey raw packaging/macos/Info.plist)
  [ "$public" = "$in_plist" ] ||
    die "the update key is not the one in Info.plist: installed apps would refuse it"

  build_settings
  export TRACKLET_SIGN_IDENTITY
  scripts/bundle.sh

  local app=${CARGO_TARGET_DIR:-target}/bundle/Tracklet.app
  local version build_number
  version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
  build_number=$(plutil -extract CFBundleVersion raw "$app/Contents/Info.plist")

  local part team
  for part in "$app" "$app/Contents/Frameworks/Sparkle.framework"; do
    team=$(codesign -dv "$part" 2>&1 | sed -n 's/^TeamIdentifier=//p')
    [ "$team" = "$TRACKLET_TEAM_ID" ] ||
      die "$part is signed by team '$team', not $TRACKLET_TEAM_ID"
  done
  local signature_of_app
  # Read whole first: `grep -q` at the end of a pipe would end it early, which `pipefail` reports.
  signature_of_app=$(codesign -dv "$app" 2>&1)
  grep -q 'flags=.*runtime' <<<"$signature_of_app" || die "the hardened runtime is off"
  # Running the app runs the dependencies' code: not where the keys are. The release workflow
  # does it in a job of its own.
  [ -n "${TRACKLET_PREBUILT:-}" ] ||
    "$app/Contents/MacOS/tracklet" --updater-check || die "the updater does not start"

  # The debug information Sentry needs to read crash reports of this very binary (ADR 0034).
  local dsym=${CARGO_TARGET_DIR:-target}/bundle/tracklet.dSYM binary_uuid dsym_uuid
  binary_uuid=$(dwarfdump --uuid "$app/Contents/MacOS/tracklet" | awk '{print $2}')
  dsym_uuid=$(dwarfdump --uuid "$dsym" | awk '{print $2}')
  [ -n "$binary_uuid" ] && [ "$binary_uuid" = "$dsym_uuid" ] ||
    die "the debug information ($dsym_uuid) is not the binary's ($binary_uuid)"
  rm -rf "$symbols"
  mkdir -p "$symbols"
  ditto "$dsym" "$symbols/tracklet.dSYM"

  rm -rf "$out"
  mkdir -p "$out"
  [ -n "$notary" ] || touch "$out/UNNOTARIZED"
  local work
  work=$(mktemp -d)
  trap "rm -rf '$work'" EXIT
  local name=Tracklet-$version-$build_number

  if [ -n "$notary" ]; then
    ditto -c -k --keepParent "$app" "$work/notarize.zip"
    notarize "$work/notarize.zip"
    xcrun stapler staple "$app"
    spctl --assess --type execute --verbose=2 "$app"
  fi

  mkdir "$work/dmg"
  ditto "$app" "$work/dmg/Tracklet.app"
  ln -s /Applications "$work/dmg/Applications"
  hdiutil create -quiet -volname Tracklet -srcfolder "$work/dmg" -ov -format UDZO "$out/$name.dmg"
  codesign --sign "$TRACKLET_SIGN_IDENTITY" --timestamp "$out/$name.dmg"
  if [ -n "$notary" ]; then
    notarize "$out/$name.dmg"
    xcrun stapler staple "$out/$name.dmg"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$out/$name.dmg"
  fi

  # The update is the app itself, stapled, in a zip signed with the update key.
  ditto -c -k --keepParent "$app" "$out/$name.zip"
  local signature
  signature=$("$tools/sign_update" "${key[@]}" "$out/$name.zip")
  grep -q '^sparkle:edSignature="[^"]*" length="[0-9]*"$' <<<"$signature" ||
    die "unexpected answer from sign_update: $signature"
  "$tools/sign_update" "${key[@]}" --verify "$out/$name.zip" \
    "$(sed 's/^sparkle:edSignature="\([^"]*\)".*/\1/' <<<"$signature")" ||
    die "the update's signature does not verify"

  # Only apps that follow the betas see an entry of the beta channel.
  local channel=
  case $version in *-*) channel='<sparkle:channel>beta</sparkle:channel>' ;; esac
  cat >"$out/appcast-item.xml" <<XML
<item>
  <title>Tracklet $version</title>
  <pubDate>$(LC_ALL=C date -u '+%a, %d %b %Y %H:%M:%S +0000')</pubDate>
  <sparkle:version>$build_number</sparkle:version>
  <sparkle:shortVersionString>$version</sparkle:shortVersionString>
  $channel
  <sparkle:minimumSystemVersion>$(plutil -extract LSMinimumSystemVersion raw packaging/macos/Info.plist)</sparkle:minimumSystemVersion>
  <sparkle:hardwareRequirements>arm64</sparkle:hardwareRequirements>
  <enclosure url="$base_url/$name.zip" type="application/octet-stream" $signature/>
</item>
XML
  feed "$out/appcast-item.xml" >"$out/appcast.xml"
  xmllint --noout "$out/appcast.xml"
  (cd "$out" && shasum -a 256 "$name.dmg" "$name.zip" >SHA256SUMS.txt)
  echo "$out: $name.dmg, $name.zip, appcast.xml${notary:+ (notarized)}; $symbols: tracklet.dSYM ($binary_uuid)"
}

publish() {
  [ $# -ge 1 ] || usage
  local host=$1
  shift
  [ -f "$out/appcast.xml" ] || die "nothing to publish: run '$0 build' first"
  [ ! -e "$out/UNNOTARIZED" ] || die "this build was not notarized"
  (cd "$out" && shasum -a 256 -c SHA256SUMS.txt >/dev/null) || die "the files changed since the build"
  local new offered
  new=$(feed_build <"$out/appcast.xml")
  offered=$(curl -fsS --max-time 20 "$feed_url" 2>/dev/null | feed_build || true)
  [ -z "$offered" ] || [ "$new" -gt "$offered" ] ||
    die "the server already offers build $offered; this one is $new"

  # The files first and the feed last, so a feed never names a file that is not there. The two
  # newest releases before this one stay, for downloads already under way.
  COPYFILE_DISABLE=1 tar -C "$out" -cf - . |
    ssh "$@" "$host" "set -e
      new=\$(mktemp -d ~/tracklet-download.new.XXXXXX)
      tar -xf - -C \"\$new\"
      mkdir -p ~/tracklet-download
      chmod 755 ~/tracklet-download
      chmod 644 \"\$new\"/*
      cp \"\$new\"/Tracklet-*.dmg \"\$new\"/Tracklet-*.zip ~/tracklet-download/
      cp \"\$new\"/Tracklet-*.dmg ~/tracklet-download/.Tracklet.dmg.new
      mv ~/tracklet-download/.Tracklet.dmg.new ~/tracklet-download/Tracklet.dmg
      cp \"\$new\"/appcast.xml ~/tracklet-download/.appcast.new
      mv ~/tracklet-download/.appcast.new ~/tracklet-download/appcast.xml
      rm -r \"\$new\"
      cd ~/tracklet-download
      for kind in dmg zip; do
        ls -t Tracklet-*.\$kind | tail -n +4 | while read -r old; do rm -- \"\$old\"; done
      done"
  echo "copied to ~/tracklet-download on $host"
  offered=$(curl -fsS --max-time 20 "$feed_url" 2>/dev/null | feed_build || true)
  [ "$offered" = "$new" ] ||
    die "$feed_url does not offer build $new yet: is DOWNLOAD_DIR set on the server (deploy/README.md)?"
  # A browser shows a download without its type as a page of characters.
  local headers
  headers=$(curl -fsSI --max-time 20 "$base_url/Tracklet.dmg" | tr -d '\r')
  grep -qi '^content-type: application/x-apple-diskimage$' <<<"$headers" ||
    die "$base_url/Tracklet.dmg is not served as a disk image: is the server up to date?"
  echo "$feed_url offers build $new; the download is $base_url/Tracklet.dmg"
}

case ${1:-} in
  compile) compile ;;
  build) shift; build "$@" ;;
  publish) shift; publish "$@" ;;
  feed) shift; feed "$@" ;;
  *) usage ;;
esac
