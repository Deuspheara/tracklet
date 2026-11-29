#!/usr/bin/env bash
# Create the (private) bucket on the first start.
set -euo pipefail
. /usr/local/lib/tracklet-backup.sh
s3 s3api head-bucket --bucket "$BUCKET" >/dev/null 2>&1 || s3 s3 mb "s3://$BUCKET"
