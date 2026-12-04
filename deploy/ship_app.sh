#!/usr/bin/env bash
# Build the browser app (apps/web) and copy it to a server that serves it under /app/
# (deploy/compose.web.yml). Run on your own machine:
#   deploy/ship_app.sh <ssh destination> [ssh options...]   e.g. deploy/ship_app.sh me@host -p 189
# The files go to ~/tracklet-web. The page replaces the old one last, so a visitor never gets a
# page whose files are not there yet. What was there before is kept in ~/tracklet-web-rollback/,
# and scripts of builds older than a week are removed.
# With ~/.tracklet/sentry.env (SENTRY_AUTH_TOKEN, SENTRY_ORG), the build uploads its source maps to
# Sentry and deletes them (README.md, "Error reports of the browser app").
set -euo pipefail
[ $# -ge 1 ] || { sed -n '2,9p' "$0" >&2; exit 1; }
cd "$(dirname "$0")/.."
host=$1
shift
sentry_env="$HOME/.tracklet/sentry.env"
if [ -f "$sentry_env" ]; then
  set -a
  # shellcheck source=/dev/null
  . "$sentry_env"
  set +a
fi
(cd apps/web && bun install --frozen-lockfile && bun run build:server)
# Source maps are uploaded, never served.
if [ -n "$(find apps/web/dist -name '*.map' -print -quit)" ]; then
  echo "ship_app: source maps are left in apps/web/dist; not shipping" >&2
  exit 1
fi
COPYFILE_DISABLE=1 tar -C apps/web/dist -cf - . |
  ssh "$@" "$host" "set -e
    new=\$(mktemp -d ~/tracklet-web.new.XXXXXX)
    tar -xf - -C \"\$new\"
    test -f \"\$new/index.html\"
    chmod -R a+rX \"\$new\"
    if [ -f ~/tracklet-web/index.html ]; then
      keep=~/tracklet-web-rollback/\$(date -u +%Y%m%dT%H%M%SZ)
      mkdir -p \"\$keep\"
      cp -a ~/tracklet-web/. \"\$keep/\"
    fi
    mkdir -p ~/tracklet-web/assets
    chmod 755 ~/tracklet-web ~/tracklet-web/assets
    # Copied, not preserved: the date of a file says when it was last shipped.
    cp \"\$new\"/assets/* ~/tracklet-web/assets/
    find \"\$new\" -maxdepth 1 -type f ! -name 'index.html*' -exec cp {} ~/tracklet-web/ \;
    cp \"\$new\"/index.html.br \"\$new\"/index.html.gz ~/tracklet-web/
    cp \"\$new/index.html\" ~/tracklet-web/.index.new
    mv ~/tracklet-web/.index.new ~/tracklet-web/index.html
    find ~/tracklet-web/assets -type f -mtime +7 -delete
    rm -r \"\$new\""
echo "the browser app is in ~/tracklet-web on $host"
