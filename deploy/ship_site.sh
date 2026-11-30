#!/usr/bin/env bash
# Copy the public website (website/) to a server that serves it at / (deploy/compose.site.yml).
# Run on your own machine:
#   deploy/ship_site.sh <ssh destination> [ssh options...]   e.g. deploy/ship_site.sh me@host -p 189
# The files go to ~/tracklet-site. Pictures and styles arrive before the pages that name them.
# Nothing there is removed.
set -euo pipefail
[ $# -ge 1 ] || { sed -n '2,6p' "$0" >&2; exit 1; }
cd "$(dirname "$0")/.."
host=$1
shift
COPYFILE_DISABLE=1 tar -C website --exclude=.DS_Store -cf - . |
  ssh "$@" "$host" "set -e
    new=\$(mktemp -d ~/tracklet-site.new.XXXXXX)
    tar -xf - -C \"\$new\"
    test -f \"\$new/index.html\"
    chmod -R a+rX \"\$new\"
    mkdir -p ~/tracklet-site
    chmod 755 ~/tracklet-site
    cp -R \"\$new/static\" ~/tracklet-site/
    cp \"\$new\"/*.html ~/tracklet-site/
    rm -r \"\$new\""
echo "the website is in ~/tracklet-site on $host"
