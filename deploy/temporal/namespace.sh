#!/bin/sh
# Create the namespace once the server answers. Finished workflows are kept for three days.
set -u
at="--address temporal:7233 -n ${TEMPORAL_NAMESPACE:?}"
for _ in $(seq 1 90); do
  temporal operator namespace describe $at >/dev/null 2>&1 && exit 0
  temporal operator namespace create $at --retention 72h >/dev/null 2>&1 && exit 0
  sleep 2
done
echo "Temporal did not answer" >&2
exit 1
