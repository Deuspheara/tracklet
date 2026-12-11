#!/usr/bin/env bash
# The copy of the backups away from this server (README.md, "A copy off the server"): the newest
# backup and the settings file as one archive, encrypted with age to a public key before it
# leaves, so this server cannot read what it has sent. Nothing there is ever deleted from here:
# the access key needs no right to, and the bucket's lifecycle removes old copies.
#   tracklet-offsite upload   send the newest complete backup, unless it was sent already
#   tracklet-offsite check    succeed while the backups and the copy are both recent
set -euo pipefail
. /usr/local/lib/tracklet-backup.sh
umask 077
sent="$BACKUPS/.offsite-sent"

# The other store, with its own key: handed over in the environment, never as arguments.
offsite() {
  AWS_ACCESS_KEY_ID=${OFFSITE_S3_ACCESS_KEY:?} AWS_SECRET_ACCESS_KEY=${OFFSITE_S3_SECRET_KEY:?} \
    AWS_DEFAULT_REGION=${OFFSITE_S3_REGION:?} aws --endpoint-url "${OFFSITE_S3_ENDPOINT:?}" "$@"
}

upload() {
  case ${OFFSITE_AGE_RECIPIENT:?} in
    age1*) ;;
    *) echo "OFFSITE_AGE_RECIPIENT is not an age public key (age1...)" >&2; exit 1 ;;
  esac
  mkdir -p "$BACKUPS"
  exec 8>"$BACKUPS/.offsite.lock"
  flock -w 3600 8 || { echo "another upload is still running" >&2; exit 1; }
  local newest copy file size stored
  newest=$(complete_backups | tail -n 1)
  [ -n "$newest" ] || return 0
  # A new bucket or store gets the newest backup at once.
  copy="$newest ${OFFSITE_S3_ENDPOINT:?} ${OFFSITE_S3_BUCKET:?}"
  [ "$(cat "$sent" 2>/dev/null)" != "$copy" ] || return 0

  # Written here first: only a whole archive is sent.
  file="$BACKUPS/.offsite.tar.age"
  trap 'rm -f "$BACKUPS/.offsite.tar.age"' EXIT
  rm -f "$file"
  tar -cf - -C "$BACKUPS" "$newest" -C /run/offsite env | age -r "$OFFSITE_AGE_RECIPIENT" -o "$file"
  size=$(stat -c %s "$file")
  offsite s3 cp "$file" "s3://$OFFSITE_S3_BUCKET/backups/$newest.tar.age" --only-show-errors >&2
  stored=$(offsite s3api head-object --bucket "$OFFSITE_S3_BUCKET" \
    --key "backups/$newest.tar.age" --query ContentLength --output text)
  [ "$stored" = "$size" ] ||
    { echo "the off-site copy of $newest has $stored bytes, not $size" >&2; exit 1; }
  echo "$copy" >"$sent"
  echo "off-site copy of $newest sent ($size bytes)" >&2
}

check() {
  tracklet-backup-fresh
  local name limit
  read -r name _ <"$sent"
  limit=$(date -u -d "-$((${BACKUP_INTERVAL_HOURS:-24} + 2)) hours" +%Y%m%dT%H%M%SZ)
  [[ "$name" > "$limit" ]]
}

case ${1:-} in
  upload) upload ;;
  check) check ;;
  *) echo "usage: tracklet-offsite upload | check" >&2; exit 1 ;;
esac
