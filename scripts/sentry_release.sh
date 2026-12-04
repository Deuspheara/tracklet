#!/bin/sh
# Names Sentry releases and records them in Sentry (docs/sentry.md). Used by the release workflow
# and the web build; crates/telemetry/src/release.rs gives the same names to the server and the
# apps, and a test there holds the two together.
#
#   scripts/sentry_release.sh name <surface>       tracklet-<surface>@<version>+<build>
#   scripts/sentry_release.sh env                  beta or production, from the version
#   scripts/sentry_release.sh install <dir>        puts sentry-cli (pinned, checked) in <dir>
#   scripts/sentry_release.sh finalize <surface>   creates the release in Sentry, marks it released
#                                                  and records a deploy to its environment; does
#                                                  nothing without SENTRY_AUTH_TOKEN
#   scripts/sentry_release.sh symbols <surface> <path>
#                                                  uploads what names a build's frames: android, the
#                                                  R8 mapping file; ios, the archive's dSYMs folder;
#                                                  desktop, the Mac app's tracklet.dSYM. Does nothing
#                                                  without SENTRY_AUTH_TOKEN
#
# <surface> is server, web, desktop, ios or android. The version is the workspace's (Cargo.toml);
# the build is TRACKLET_BUILD_NUMBER, else the time of the commit. `finalize` takes the
# environment from TRACKLET_SENTRY_ENVIRONMENT, else from `env`, and runs $SENTRY_CLI, else the
# sentry-cli on the PATH. The organisation comes with the token (an organisation token).
set -eu
cd "$(dirname "$0")/.."

die() { echo "sentry_release: $*" >&2; exit 1; }
usage() { sed -n '2,20p' "$0" >&2; exit 2; }

# The sentry-cli release `install` takes; each file's SHA-256 is the one GitHub lists for it.
CLI_VERSION=3.8.2

surface() {
    case ${1:-} in
        server | web | desktop | ios | android) ;;
        *) die "the surface is server, web, desktop, ios or android, not '${1:-}'" ;;
    esac
}

version() {
    v=$(sed -n '/^\[workspace\.package\]/,/^\[workspace\.dependencies\]/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
    [ -n "$v" ] || die "no version in Cargo.toml"
    echo "$v"
}

build() {
    b=${TRACKLET_BUILD_NUMBER:-$(git log -1 --format=%ct)}
    case $b in '' | *[!0-9]*) die "the build number '$b' is not digits" ;; esac
    echo "$b"
}

# Assigned first: `set -e` does not see a failure inside a word of `echo`.
name() {
    surface "$1"
    v=$(version)
    b=$(build)
    echo "tracklet-$1@$v+$b"
}

environment() {
    v=$(version)
    case $v in *-beta.*) echo beta ;; *) echo production ;; esac
}

install() {
    dir=${1:?"usage: $0 install <dir>"}
    case $(uname -s)-$(uname -m) in
        Darwin-*)
            file=Darwin-universal
            want=2d1b118fa46960ba5e8e0cca9a6e197366905776a0ddc5a89c7d05a3908b77db ;;
        Linux-x86_64)
            file=Linux-x86_64
            want=c958865f9d4000183509ea21b1f04925d5390de6d8d87386b9e69f2b305070c3 ;;
        Linux-aarch64 | Linux-arm64)
            file=Linux-aarch64
            want=b6e49fca868a36d20da2ada1832a0ce2f9ac7012c128207518b09d6b6c991f4d ;;
        *) die "no sentry-cli pinned for $(uname -s) $(uname -m)" ;;
    esac
    mkdir -p "$dir"
    curl -fsSL --retry 3 -o "$dir/sentry-cli.download" \
        "https://github.com/getsentry/sentry-cli/releases/download/$CLI_VERSION/sentry-cli-$file"
    if command -v sha256sum >/dev/null; then
        got=$(sha256sum "$dir/sentry-cli.download" | cut -d' ' -f1)
    else
        got=$(shasum -a 256 "$dir/sentry-cli.download" | cut -d' ' -f1)
    fi
    [ "$got" = "$want" ] || { rm -f "$dir/sentry-cli.download"; die "sentry-cli $CLI_VERSION is not the file pinned here"; }
    chmod 755 "$dir/sentry-cli.download"
    mv "$dir/sentry-cli.download" "$dir/sentry-cli"
    echo "sentry-cli $CLI_VERSION in $dir"
}

finalize() {
    surface "$1"
    if [ -z "${SENTRY_AUTH_TOKEN:-}" ]; then
        echo "sentry_release: no SENTRY_AUTH_TOKEN, nothing sent to Sentry"
        return 0
    fi
    cli=${SENTRY_CLI:-sentry-cli}
    release=$(name "$1")
    env=${TRACKLET_SENTRY_ENVIRONMENT:-$(environment)}
    project=tracklet-$1
    "$cli" releases new --project "$project" "$release"
    "$cli" releases finalize --project "$project" "$release"
    "$cli" deploys new --project "$project" --release "$release" --env "$env"
    echo "Sentry: $release released to $env"
}

# The R8 mapping goes up as it is: Sentry names it by a UUID of its contents, which the Android
# build put in the app (apps/mobile/androidApp/build.gradle.kts, SentryMappingId). The dSYMs go up
# without sources.
symbols() {
    surface "$1"
    path=${2:-}
    [ -e "$path" ] || die "nothing at '$path'"
    if [ -z "${SENTRY_AUTH_TOKEN:-}" ]; then
        echo "sentry_release: no SENTRY_AUTH_TOKEN, nothing sent to Sentry"
        return 0
    fi
    cli=${SENTRY_CLI:-sentry-cli}
    project=tracklet-$1
    case $1 in
        android) "$cli" upload-proguard --project "$project" --require-one "$path" ;;
        ios) "$cli" debug-files upload --project "$project" --type dsym "$path" ;;
        # Waits until Sentry has read it: the release fails if it could not (ADR 0034).
        desktop) "$cli" debug-files upload --project "$project" --type dsym --wait "$path" ;;
        *) die "symbols are for android, ios or desktop, not '$1'" ;;
    esac
    echo "Sentry: the symbols of $(name "$1") in $project"
}

case ${1:-} in
    name) name "${2:-}" ;;
    env) environment ;;
    install) install "${2:-}" ;;
    finalize) finalize "${2:-}" ;;
    symbols) symbols "${2:-}" "${3:-}" ;;
    *) usage ;;
esac
