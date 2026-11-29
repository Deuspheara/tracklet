#!/usr/bin/env bash
# Copy the committed code to a server that cannot fetch this repository, then run
# `deploy/ctl.sh upgrade` there. Run on your own machine:
#   deploy/ship.sh <ssh destination> [ssh options...]      e.g. deploy/ship.sh me@host -p 189
# The files go to ~/tracklet on the server; deploy/.env and deploy/backups there are left alone.
set -euo pipefail
[ $# -ge 1 ] || { sed -n '2,5p' "$0" >&2; exit 1; }
cd "$(dirname "$0")/.."
host=$1
shift
version=$(git rev-parse --short=12 HEAD)
# Everything but .env and the backups (which belong to root) is replaced, so files deleted here do
# not linger there. The archive is received whole before anything is removed.
git archive --format=tar HEAD | gzip |
  ssh "$@" "$host" "set -e
    archive=\$(mktemp ~/tracklet.tar.XXXXXX)
    cat >\"\$archive\"
    tar -tzf \"\$archive\" >/dev/null
    mkdir -p ~/tracklet/deploy
    find ~/tracklet -mindepth 1 -maxdepth 1 ! -name deploy -exec rm -rf {} +
    find ~/tracklet/deploy -mindepth 1 -maxdepth 1 ! -name .env ! -name backups -exec rm -rf {} +
    tar -xzf \"\$archive\" -C ~/tracklet
    echo $version >~/tracklet/deploy/VERSION
    rm \"\$archive\""
echo "version $version is in ~/tracklet on $host"
