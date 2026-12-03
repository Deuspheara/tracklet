#!/usr/bin/env bash
# Take one backup, then delete the ones past retention. Prints the new backup's name.
set -euo pipefail
. /usr/local/lib/tracklet-backup.sh
umask 077
mkdir -p "$BACKUPS"

exec 9>"$BACKUPS/.lock"
flock -w 600 9 || { echo "another backup is still running" >&2; exit 1; }

name=$(date -u +%Y%m%dT%H%M%SZ)
while [ -e "$BACKUPS/$name" ]; do sleep 1; name=$(date -u +%Y%m%dT%H%M%SZ); done
work="$BACKUPS/.partial"
rm -rf "$work"
mkdir -p "$work"

# The database first: every object it refers to was stored before its row was written.
# Without the token vault's rows (ADR 0031): no backup holds a token, sealed or not.
pg_dump --format=custom --exclude-table-data=connector_tokens --file="$work/db.dump"
pg_restore --list "$work/db.dump" >/dev/null
(cd "$work" && sha256sum db.dump >db.dump.sha256)

# Temporal's databases, where this deployment has them. Separate dumps are not one moment: the
# product's database is the truth, and running syncs are started again after a restore.
for db in $(temporal_databases); do
  pg_dump --format=custom --file="$work/$db.dump" "$db"
  pg_restore --list "$work/$db.dump" >/dev/null
  (cd "$work" && sha256sum "$db.dump" >"$db.dump.sha256")
done

# Unchanged objects are hard links into the previous backup, so they take no extra space.
previous=$(complete_backups | tail -n 1)
if [ -n "$previous" ]; then
  cp -al "$BACKUPS/$previous/objects" "$work/objects" 2>/dev/null ||
    { rm -rf "$work/objects"; cp -a "$BACKUPS/$previous/objects" "$work/objects"; }
fi
mkdir -p "$work/objects"
s3 s3 sync "s3://$BUCKET" "$work/objects" --delete --only-show-errors

{
  echo "created=$name"
  echo "version=${TRACKLET_VERSION:-unknown}"
  echo "database_bytes=$(stat -c %s "$work/db.dump")"
  for db in $(temporal_databases); do echo "${db}_bytes=$(stat -c %s "$work/$db.dump")"; done
  echo "objects=$(find "$work/objects" -type f | wc -l | tr -d ' ')"
} >"$work/manifest.txt"
mv "$work" "$BACKUPS/$name"

# Retention: drop what is older than BACKUP_KEEP_DAYS, but never the newest BACKUP_KEEP_MIN.
cutoff=$(date -u -d "-${BACKUP_KEEP_DAYS:-14} days" +%Y%m%dT%H%M%SZ)
complete_backups | head -n "-${BACKUP_KEEP_MIN:-3}" | while read -r old; do
  if [[ "$old" < "$cutoff" ]]; then
    rm -rf "${BACKUPS:?}/$old"
    echo "removed old backup $old" >&2
  fi
done
echo "$name"
