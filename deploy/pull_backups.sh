#!/usr/bin/env bash
# Keep a copy of the server's backups and .env on this machine. Run it daily:
#   deploy/pull_backups.sh <source> <directory>
#   deploy/pull_backups.sh you@server:tracklet/deploy ~/tracklet-backups
# <source> is the server's deploy directory as rsync names it. Extra ssh options go in
# RSYNC_RSH="ssh -p 189". The backups belong to root on the server: sign in with an account that
# may read them, or set RSYNC_REMOTE="sudo -n rsync". Nothing is ever deleted here, so a lost or
# emptied server cannot empty the copy. Fails unless the newest copied backup is complete,
# matches its checksum and is younger than MAX_AGE_HOURS (48).
set -euo pipefail
[ $# -eq 2 ] || { sed -n '2,10p' "$0" >&2; exit 1; }
source=${1%/}
dir=$2
# The copy holds the database and every secret of the server.
umask 077
mkdir -p "$dir/backups"
chmod 700 "$dir"
remote=()
if [ -n "${RSYNC_REMOTE:-}" ]; then remote=(--rsync-path="$RSYNC_REMOTE"); fi
# -H: unchanged stored files are hard links from one backup to the next.
# Not the work files, which come and go.
rsync -aH --exclude='.*' ${remote[@]+"${remote[@]}"} "$source/backups/" "$dir/backups/"
rsync -a ${remote[@]+"${remote[@]}"} "$source/.env" "$dir/env"
chmod 600 "$dir/env"

newest=
for manifest in "$dir"/backups/[0-9]*/manifest.txt; do
  if [ -f "$manifest" ]; then newest=$(dirname "$manifest"); fi
done
[ -n "$newest" ] || { echo "no complete backup in $dir/backups" >&2; exit 1; }
name=$(basename "$newest")
(cd "$newest" && shasum -a 256 -c db.dump.sha256 >/dev/null) ||
  { echo "the copy of $name does not match its checksum" >&2; exit 1; }
# The name is the UTC time it was made (macOS date, then GNU date).
made=$(date -j -u -f %Y%m%dT%H%M%SZ "$name" +%s 2>/dev/null ||
  date -u -d "${name:0:8} ${name:9:2}:${name:11:2}:${name:13:2}" +%s)
age=$((($(date -u +%s) - made) / 3600))
[ "$age" -le "${MAX_AGE_HOURS:-48}" ] ||
  { echo "the newest backup, $name, is $age hours old: are backups still running?" >&2; exit 1; }
echo "copied to $dir; newest backup $name ($age hours old) matches its checksum"
