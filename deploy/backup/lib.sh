# Shared by the backup scripts. A backup is a directory /backups/<UTC time> holding db.dump,
# Temporal's two dumps where there are such databases, their checksums, a copy of every stored
# object and manifest.txt (written last).
BACKUPS=/backups
BUCKET=${S3_BUCKET:-tracklet-files}
export AWS_ACCESS_KEY_ID=${S3_ACCESS_KEY:?} AWS_SECRET_ACCESS_KEY=${S3_SECRET_KEY:?}
export AWS_DEFAULT_REGION=us-east-1
# S3 compatible stores do not all know the newer integrity headers.
export AWS_REQUEST_CHECKSUM_CALCULATION=when_required AWS_RESPONSE_CHECKSUM_VALIDATION=when_required

s3() { aws --endpoint-url "${S3_ENDPOINT:-http://storage:9000}" "$@"; }

# Temporal's databases that exist on the server, by name.
temporal_databases() {
  psql -v ON_ERROR_STOP=1 -qAtc \
    "SELECT datname FROM pg_database WHERE datname IN ('temporal', 'temporal_visibility') ORDER BY 1"
}

# Complete backups, oldest first.
complete_backups() {
  local d
  for d in "$BACKUPS"/[0-9]*; do
    if [ -f "$d/manifest.txt" ]; then basename "$d"; fi
  done | sort
}
