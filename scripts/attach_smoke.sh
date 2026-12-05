#!/usr/bin/env bash
# Real upload round trip against the running object store (docker compose up -d --wait postgres nats minio):
# presign -> PUT -> insert Attachment -> presigned GET -> byte-compare, plus the authz/limit cases.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test -q -p server --test it attachments:: -- --nocapture
echo "attach smoke: ok"
