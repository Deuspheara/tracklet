#!/bin/sh
# Release Tracklet: set the version everywhere, commit, tag and push. CI builds, signs and
# publishes the rest (docs/releases.md).
#
#   scripts/release.sh 0.2.0           a release: everyone is offered it
#   scripts/release.sh 0.2.0-beta.1    a beta: a pre-release, offered to those who follow betas
set -eu
cd "$(dirname "$0")/.."

die() { echo "release: $*" >&2; exit 1; }
version=${1:-}
echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-beta\.[0-9]+)?$' ||
    die "usage: $0 X.Y.Z or X.Y.Z-beta.N"
tag=v$version

[ "$(git branch --show-current)" = main ] || die "release from main"
[ -z "$(git status --porcelain)" ] || die "commit or put away your changes first"
git fetch -q --tags origin main
git merge-base --is-ancestor origin/main HEAD || die "main is behind origin/main"
! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || die "$tag exists already"

# A new file written beside the old one, as `sed -i` differs between systems.
edit() {
    sed "$2" "$1" >"$1.new" && cat "$1.new" >"$1" && rm "$1.new"
}
edit Cargo.toml "/^\[workspace\.package\]/,/^\[workspace\.dependencies\]/s/^version *= *\".*\"/version = \"$version\"/"
# The stores take numbers only: a beta of the phone apps says which version it leads to.
edit apps/mobile/version.xcconfig "s/^MARKETING_VERSION *=.*/MARKETING_VERSION = ${version%%-*}/"
cargo update -q --workspace --offline

git add Cargo.toml Cargo.lock apps/mobile/version.xcconfig
# Each release is its own commit: its time is the build number updates are compared by.
git diff --cached --quiet && die "the code already says $version: nothing to release"
git commit -q -m "chore: release $tag"
git tag -a "$tag" -m "Tracklet $version"
git push --atomic origin main "$tag"
echo "pushed $tag: approve the release run on GitHub (Actions, release)"
