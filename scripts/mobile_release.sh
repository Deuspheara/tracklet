#!/bin/sh
# Builds what is uploaded to Google Play and to TestFlight, and uploads nothing (docs/mobile-release.md).
#
#   scripts/mobile_release.sh android   the signed bundle and APK    (the upload key)
#   scripts/mobile_release.sh ios       the signed archive and .ipa  (DEVELOPMENT_TEAM)
#   scripts/mobile_release.sh check     both builds unsigned, to see that they build
#
# CI signs Android apart from the build, so that nothing the build runs can read the upload key
# (release.yml): `android-compile` writes the unsigned bundle, APK and R8 mapping, and
# `android-sign`, on another runner, signs those files without Gradle (needs ANDROID_HOME).
#
# Settings come from the environment, or from ~/.tracklet/release.env. The upload key defaults to
# ~/.tracklet/upload.jks, alias "upload", its password in the login keychain (item
# "tracklet-android-upload"); TRACKLET_KEYSTORE and its three more name another.
# The build number is the time of the last commit, as in CI (release.yml), so that it only grows
# whichever machine builds; TRACKLET_BUILD_NUMBER replaces it. For CI, an App Store
# Connect API key (TRACKLET_APPSTORE_KEY, a .p8 file, with TRACKLET_APPSTORE_KEY_ID and
# TRACKLET_APPSTORE_ISSUER) signs iOS without an account in Xcode, and TRACKLET_IOS_UPLOAD=1
# sends the build to TestFlight instead of writing the .ipa.
set -eu

what=${1:?"say android, android-compile, android-sign, ios or check"}
root=$(cd "$(dirname "$0")/.." && pwd)
mobile="$root/apps/mobile"
out="$mobile/build/release"
JAVA_HOME=${JAVA_HOME:-$(/usr/libexec/java_home -v 21)}
export JAVA_HOME

# Settings of this machine; what the environment already says wins.
settings=${TRACKLET_RELEASE_ENV:-$HOME/.tracklet/release.env}
if [ -f "$settings" ]; then
    given_team=${DEVELOPMENT_TEAM:-}
    # shellcheck source=/dev/null
    . "$settings"
    [ -z "$given_team" ] || DEVELOPMENT_TEAM=$given_team
fi

# The upload key, for Gradle to find in its environment.
upload_key() {
    TRACKLET_KEYSTORE=${TRACKLET_KEYSTORE:-$HOME/.tracklet/upload.jks}
    [ -f "$TRACKLET_KEYSTORE" ] || {
        echo "no upload key at $TRACKLET_KEYSTORE, see docs/mobile-release.md" >&2
        exit 1
    }
    TRACKLET_KEY_ALIAS=${TRACKLET_KEY_ALIAS:-upload}
    if [ -z "${TRACKLET_KEYSTORE_PASSWORD:-}" ]; then
        TRACKLET_KEYSTORE_PASSWORD=$(security find-generic-password \
            -s tracklet-android-upload -a upload -w) || {
            echo "no password for the upload key in the keychain, see docs/mobile-release.md" >&2
            exit 1
        }
    fi
    TRACKLET_KEY_PASSWORD=${TRACKLET_KEY_PASSWORD:-$TRACKLET_KEYSTORE_PASSWORD}
    export TRACKLET_KEYSTORE TRACKLET_KEY_ALIAS TRACKLET_KEYSTORE_PASSWORD TRACKLET_KEY_PASSWORD
}

setting() { sed -n "s/^$1 *= *//p" "$mobile/version.xcconfig"; }
version=$(setting MARKETING_VERSION)
# The stores refuse a number they have had, or a smaller one than the last: version.xcconfig's
# would be both after one upload from CI.
build=${TRACKLET_BUILD_NUMBER:-$(git -C "$root" log -1 --format=%ct)}
case $build in
'' | *[!0-9]*)
    echo "the build number must be digits, not '$build'" >&2
    exit 1
    ;;
esac
# Gradle reads it from here; Xcode is given it below.
TRACKLET_BUILD_NUMBER=$build
export TRACKLET_BUILD_NUMBER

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

# Signs what `android-compile` wrote, as Gradle would: the bundle as a jar, the APK with the
# v2 scheme. The passwords are read from the environment, so no command line holds them.
sign_android() {
    bundle="$out/Tracklet-$version-$build.aab"
    unsigned="$out/Tracklet-$version-$build-unsigned.apk"
    apk="$out/Tracklet-$version-$build.apk"
    for file in "$bundle" "$unsigned"; do
        [ -f "$file" ] || {
            echo "nothing to sign at $file" >&2
            exit 1
        }
    done
    tools=$(find "${ANDROID_HOME:?the Android SDK}/build-tools" -mindepth 1 -maxdepth 1 |
        sort -V | tail -1)
    "$JAVA_HOME/bin/jarsigner" -keystore "$TRACKLET_KEYSTORE" \
        -storepass:env TRACKLET_KEYSTORE_PASSWORD -keypass:env TRACKLET_KEY_PASSWORD \
        -sigalg SHA256withRSA -digestalg SHA-256 "$bundle" "$TRACKLET_KEY_ALIAS" >/dev/null
    "$JAVA_HOME/bin/jarsigner" -verify "$bundle" | grep -q "jar verified" || {
        echo "the bundle is not signed" >&2
        exit 1
    }
    # Aligned before signing, native libraries on 16 KB pages as Play asks.
    "$tools/zipalign" -f -P 16 4 "$unsigned" "$apk"
    "$tools/apksigner" sign --ks "$TRACKLET_KEYSTORE" --ks-key-alias "$TRACKLET_KEY_ALIAS" \
        --ks-pass env:TRACKLET_KEYSTORE_PASSWORD --key-pass env:TRACKLET_KEY_PASSWORD \
        --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled false \
        --v4-signing-enabled false "$apk"
    "$tools/apksigner" verify "$apk"
    rm "$unsigned"
    echo "Android, signed: $apk"
}

archive() {
    cd "$mobile/iosApp"
    xcodegen generate -q
    xcodebuild -project Tracklet.xcodeproj -scheme Tracklet -configuration Release \
        -destination 'generic/platform=iOS' -derivedDataPath ../build/ios-release \
        -archivePath "$out/Tracklet-$version-$build.xcarchive" -quiet \
        CURRENT_PROJECT_VERSION="$build" "$@" archive
}

# App Store Connect refuses a build made by a beta Xcode (error 90534), after the upload. A beta's
# Info.plist names the beta icon; `xcodebuild -version` does not say "beta". DEVELOPER_DIR picks
# another Xcode. What the previous Xcode compiled is thrown away when it changes: the shared Kotlin
# framework holds Swift compiled by it, which the next one refuses to link.
release_xcode() {
    developer=${DEVELOPER_DIR:-$(xcode-select -p)}
    app=${developer%/Contents/Developer}
    if [ "$(plutil -extract CFBundleIconName raw "$app/Contents/Info.plist" 2>/dev/null)" = XcodeBeta ]; then
        echo "$app is a beta: App Store Connect refuses its builds. Set DEVELOPER_DIR to a release" >&2
        echo "Xcode's Contents/Developer, or select one with xcode-select (docs/mobile-release.md)." >&2
        exit 1
    fi
    xcode=$(plutil -extract ProductBuildVersion raw "$app/Contents/version.plist")
    stamp="$mobile/build/ios-release/xcode-build"
    if [ "$(cat "$stamp" 2>/dev/null)" != "$xcode" ]; then
        rm -rf "$mobile/build/ios-release" "$mobile/shared/build/xcode-frameworks"
        mkdir -p "$mobile/build/ios-release"
        echo "$xcode" >"$stamp"
    fi
    echo "Xcode $(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist") ($xcode)"
}

case $what in
android)
    upload_key
    android
    cp androidApp/build/outputs/apk/release/androidApp-release.apk "$out/Tracklet-$version-$build.apk"
    # Gradle leaves a build unsigned without a word: say so here instead.
    "$JAVA_HOME/bin/jarsigner" -verify "$out/Tracklet-$version-$build.aab" | grep -q "jar verified" || {
        echo "the bundle is not signed" >&2
        exit 1
    }
    echo "Android, signed: $out/Tracklet-$version-$build.apk"
    ;;
ios)
    : "${DEVELOPMENT_TEAM:?the Apple developer team id}"
    release_xcode
    set -- -allowProvisioningUpdates
    if [ -n "${TRACKLET_APPSTORE_KEY:-}" ]; then
        set -- "$@" -authenticationKeyPath "$TRACKLET_APPSTORE_KEY" \
            -authenticationKeyID "${TRACKLET_APPSTORE_KEY_ID:?the id of that key}" \
            -authenticationKeyIssuerID "${TRACKLET_APPSTORE_ISSUER:?the issuer id}"
    fi
    archive "$@" DEVELOPMENT_TEAM="$DEVELOPMENT_TEAM" CODE_SIGN_STYLE=Automatic
    # "export" writes the .ipa here, to upload from Xcode or Transporter; "upload" sends it.
    destination=export
    [ "${TRACKLET_IOS_UPLOAD:-}" != 1 ] || destination=upload
    options="$out/ExportOptions.plist"
    cat >"$options" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>method</key><string>app-store-connect</string>
<key>destination</key><string>$destination</string>
<key>teamID</key><string>$DEVELOPMENT_TEAM</string>
<key>uploadSymbols</key><true/>
</dict></plist>
PLIST
    xcodebuild -exportArchive -archivePath "$out/Tracklet-$version-$build.xcarchive" \
        -exportOptionsPlist "$options" -exportPath "$out/ios" "$@" -quiet
    echo "iOS ($destination): $out/ios"
    ;;
android-compile)
    unset TRACKLET_KEYSTORE
    android
    cp androidApp/build/outputs/apk/release/androidApp-release-unsigned.apk \
        "$out/Tracklet-$version-$build-unsigned.apk"
    cp androidApp/build/outputs/mapping/release/mapping.txt "$out/mapping.txt"
    echo "Android, unsigned: $out"
    ;;
android-sign)
    upload_key
    sign_android
    ;;
check)
    unset TRACKLET_KEYSTORE
    android
    archive CODE_SIGNING_ALLOWED=NO
    echo "iOS (unsigned): $out/Tracklet-$version-$build.xcarchive"
    ;;
*)
    echo "say android, android-compile, android-sign, ios or check" >&2
    exit 1
    ;;
esac
