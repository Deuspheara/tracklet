#!/usr/bin/env bash
# Replace the database with the one of a backup and put its objects back. The server must be
# stopped (./ctl.sh restore does that).
set -euo pipefail
. /usr/local/lib/tracklet-backup.sh
name=${1:?usage: tracklet-restore <backup name>}
case "$name" in */* | .*) echo "not a backup name: $name" >&2; exit 1 ;; esac
src="$BACKUPS/$name"
[ -f "$src/manifest.txt" ] || { echo "no complete backup $name" >&2; exit 1; }
(cd "$src" && for sum in *.sha256; do sha256sum --quiet -c "$sum"; done)

echo "restoring the database of $name"
dropdb --force --if-exists "$PGDATABASE"
createdb "$PGDATABASE"
pg_restore --exit-on-error --no-owner --dbname="$PGDATABASE" "$src/db.dump"

# Clients may have seen changes made after this backup, and the server would number new changes
# the same way. Jumping ahead makes every client load the workspace afresh; snapshots older than
# the jump are dropped (the server writes new ones).
psql -v ON_ERROR_STOP=1 -qc "
  BEGIN;
  UPDATE workspace_sync_state
     SET last_sync_id = last_sync_id + 1000000,
         min_retained_sync_id = last_sync_id + 1000000;
  DELETE FROM snapshots;
  COMMIT;"

for db in temporal temporal_visibility; do
  [ -f "$src/$db.dump" ] || continue
  echo "restoring the database $db"
  psql -v ON_ERROR_STOP=1 -qAt <<'SQL'
SELECT 'CREATE ROLE temporal' WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'temporal') \gexec
SQL
  dropdb --force --if-exists "$db"
  createdb --owner=temporal "$db"
  pg_restore --exit-on-error --no-owner --role=temporal --dbname="$db" "$src/$db.dump"
done

echo "restoring $(find "$src/objects" -type f | wc -l | tr -d ' ') objects"
s3 s3 cp --recursive "$src/objects" "s3://$BUCKET" --only-show-errors
echo "restored $name"
