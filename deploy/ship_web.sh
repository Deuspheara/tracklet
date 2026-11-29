#!/usr/bin/env bash
# Copy the older browser build (the desktop app in WebAssembly: target/web-dist, from
# scripts/web_build.sh) to a server that serves it under /app/ (deploy/compose.web.yml). Run on your own machine:
#   deploy/ship_web.sh <ssh destination> [ssh options...]   e.g. deploy/ship_web.sh me@host -p 189
# The files go to ~/tracklet-web. The new page replaces the old one after its files, then the
# script that keeps a copy of them (sw.js), so a visitor never gets a page whose files are not there
# yet; files of earlier builds older than a week are removed.
# /app/ is where `deploy/ship_app.sh` puts the React app. This script refuses to replace it unless
# run with REPLACE_REACT_APP=1.
set -euo pipefail
[ $# -ge 1 ] || { sed -n '2,10p' "$0" >&2; exit 1; }
cd "$(dirname "$0")/.."
[ -f target/web-dist/index.html ] || { echo "ship_web: run scripts/web_build.sh first" >&2; exit 1; }
host=$1
shift
# Only the React app keeps its files in an assets/ directory.
if [ "${REPLACE_REACT_APP:-}" != 1 ] && ssh "$@" "$host" 'test -d ~/tracklet-web/assets'; then
  echo "ship_web: $host serves the React app under /app/; REPLACE_REACT_APP=1 replaces it" >&2
  exit 1
fi
COPYFILE_DISABLE=1 tar -C target/web-dist -cf - . |
  ssh "$@" "$host" "set -e
    mkdir -p ~/tracklet-web
    new=\$(mktemp -d ~/tracklet-web.new.XXXXXX)
    tar -xf - -C \"\$new\"
    test -f \"\$new/index.html\"
    chmod -R a+rX \"\$new\"
    touch \"\$new\"/*
    chmod 755 ~/tracklet-web
    find \"\$new\" -maxdepth 1 -type f ! -name index.html ! -name sw.js -exec cp -p {} ~/tracklet-web/ \;
    for page in index.html sw.js; do
      cp -p \"\$new/\$page\" ~/tracklet-web/.\$page.new
      mv ~/tracklet-web/.\$page.new ~/tracklet-web/\$page
    done
    find ~/tracklet-web -maxdepth 1 -type f \\( -name 'tracklet-*' -o -name 'boot-*' \\) -mtime +7 -delete
    rm -r \"\$new\""
echo "the browser app is in ~/tracklet-web on $host"
