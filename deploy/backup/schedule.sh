#!/usr/bin/env bash
# The backup service: back up whenever the newest backup is older than BACKUP_INTERVAL_HOURS.
set -uo pipefail
trap 'exit 0' TERM INT
while true; do
  if ! tracklet-backup-fresh 0; then
    if name=$(tracklet-backup); then
      echo "backup $name done"
    else
      echo "BACKUP FAILED: trying again in 5 minutes" >&2
    fi
  fi
  if [ -n "${OFFSITE_S3_ENDPOINT:-}" ]; then
    tracklet-offsite upload || echo "OFF-SITE UPLOAD FAILED: trying again in 5 minutes" >&2
  fi
  sleep 300 &
  wait $!
done
