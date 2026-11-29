#!/bin/sh
# Builds what is uploaded to Google Play and to TestFlight, and uploads nothing (docs/mobile-release.md).
#
#   scripts/mobile_release.sh android   the signed bundle   (TRACKLET_KEYSTORE and its three more)
#   scripts/mobile_release.sh ios       the signed archive and .ipa  (DEVELOPMENT_TEAM)
#   scripts/mobile_release.sh check     both builds unsigned, to see that they build
set -eu

what=${1:?"say android, ios or check"}
root=$(cd "$(dirname "$0")/.." && pwd)
mobile="$root/apps/mobile"
out="$mobile/build/release"
JAVA_HOME=${JAVA_HOME:-$(/usr/libexec/java_home -v 21)}
export JAVA_HOME

setting() { sed -n "s/^$1 *= *//p" "$mobile/version.xcconfig"; }
version=$(setting MARKETING_VERSION)
build=$(setting CURRENT_PROJECT_VERSION)

# What is uploaded must be a commit one can come back to.
if [ "$what" != check ] && [ -n "$(git -C "$root" status --porcelain -- apps/mobile)" ]; then
    echo "apps/mobile has changes that are not committed" >&2
    exit 1
fi
mkdir -p "$out"

android() {
    cd "$mobile"
    ./gradlew -q :androidApp:checkReleaseSize :androidApp:bundleRelease
    cp androidApp/build/outputs/bundle/release/androidApp-release.aab "$out/Tracklet-$version-$build.aab"
    echo "Android: $out/Tracklet-$version-$build.aab"
}

archive() {
    cd "$mobile/iosApp"
    xcodegen generate -q
    xcodebuild -project Tracklet.xcodeproj -scheme Tracklet -configuration Release \
        -destination 'generic/platform=iOS' -derivedDataPath ../build/ios-release \
        -archivePath "$out/Tracklet-$version-$build.xcarchive" -quiet "$@" archive
}

case $what in
android)
    : "${TRACKLET_KEYSTORE:?the upload key store, see docs/mobile-release.md}"
    : "${TRACKLET_KEYSTORE_PASSWORD:?}" "${TRACKLET_KEY_ALIAS:?}" "${TRACKLET_KEY_PASSWORD:?}"
    android
    ;;
ios)
    : "${DEVELOPMENT_TEAM:?the Apple developer team id}"
    archive -allowProvisioningUpdates DEVELOPMENT_TEAM="$DEVELOPMENT_TEAM" CODE_SIGN_STYLE=Automatic
    # "export" writes the .ipa here: uploading is done from Xcode or Transporter, by hand.
    options="$out/ExportOptions.plist"
    cat >"$options" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>method</key><string>app-store-connect</string>
<key>destination</key><string>export</string>
<key>teamID</key><string>$DEVELOPMENT_TEAM</string>
<key>uploadSymbols</key><true/>
</dict></plist>
PLIST
    xcodebuild -exportArchive -archivePath "$out/Tracklet-$version-$build.xcarchive" \
        -exportOptionsPlist "$options" -exportPath "$out/ios" -allowProvisioningUpdates -quiet
    echo "iOS: $out/ios"
    ;;
check)
    android
    archive CODE_SIGNING_ALLOWED=NO
    echo "iOS (unsigned): $out/Tracklet-$version-$build.xcarchive"
    ;;
*)
    echo "say android, ios or check" >&2
    exit 1
    ;;
esac
