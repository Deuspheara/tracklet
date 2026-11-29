#!/usr/bin/env bash
# Succeeds while the newest backup is younger than the interval plus a grace of $1 hours
# (default 2; used by the healthcheck, so a backup that keeps failing shows as unhealthy).
set -uo pipefail
. /usr/local/lib/tracklet-backup.sh
newest=$(complete_backups | tail -n 1)
[ -n "$newest" ] || exit 1
hours=$((${BACKUP_INTERVAL_HOURS:-24} + ${1:-2}))
limit=$(date -u -d "-$hours hours" +%Y%m%dT%H%M%SZ)
[[ "$newest" > "$limit" ]]
