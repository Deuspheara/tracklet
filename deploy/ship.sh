#!/usr/bin/env bash
# Copy the committed code to a server that cannot fetch this repository, then run
# `deploy/ctl.sh upgrade` there. Run on your own machine:
#   deploy/ship.sh <ssh destination> [ssh options...]      e.g. deploy/ship.sh me@host -p 189
# The files go to ~/tracklet on the server; deploy/.env, deploy/backups and deploy/secrets (the
# token vault's keys) there are left alone.
set -euo pipefail
[ $# -ge 1 ] || { sed -n '2,5p' "$0" >&2; exit 1; }
cd "$(dirname "$0")/.."
host=$1
shift
version=$(git rev-parse --short=12 HEAD)
# The commit's time: Sentry releases are numbered by it (docs/sentry.md).
build=$(git log -1 --format=%ct HEAD)
# Everything but .env, the backups (which belong to root) and the vault keys is replaced, so files deleted here do
# not linger there. The archive is received whole before anything is removed.
git archive --format=tar HEAD | gzip |
  ssh "$@" "$host" "set -e
    archive=\$(mktemp ~/tracklet.tar.XXXXXX)
    cat >\"\$archive\"
    tar -tzf \"\$archive\" >/dev/null
    mkdir -p ~/tracklet/deploy
    find ~/tracklet -mindepth 1 -maxdepth 1 ! -name deploy -exec rm -rf {} +
    find ~/tracklet/deploy -mindepth 1 -maxdepth 1 ! -name .env ! -name backups ! -name secrets -exec rm -rf {} +
    tar -xzf \"\$archive\" -C ~/tracklet
    echo $version >~/tracklet/deploy/VERSION
    echo $build >~/tracklet/deploy/BUILD
    rm \"\$archive\""
echo "version $version is in ~/tracklet on $host"
