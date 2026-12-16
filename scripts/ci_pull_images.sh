#!/usr/bin/env bash
# Gives the CI runners the images that docker compose needs for its services, without a Docker Hub
# account. Each image is pulled from a public mirror by digest, then tagged with the name that
# docker-compose.yml uses, so `docker compose up` finds it locally and does not pull from Docker Hub.
# Digests are pinned: a changed tag upstream cannot change what the tests run on.
# Usage: scripts/ci_pull_images.sh
set -euo pipefail

MIRROR=mirror.gcr.io

# <name used by docker-compose.yml> <path on the mirror>@<digest>
images=(
  "postgres:18 library/postgres@sha256:c699303802144847d238196173655dbbecf7a96aeca1565f2b02eb671a1f0b6b"
  "nats:2.11-alpine library/nats@sha256:e4bf19f15fd3218814a4e3c9e0064e1334bd8aa20d5984b9f1a0afd084f8cc00"
  "rustfs/rustfs:1.0.6 rustfs/rustfs@sha256:ee717072290bec9b11abfc0365f8310b00df1cd9b3639943edae47bdef05044a"
  "amazon/aws-cli:2.42.5 amazon/aws-cli@sha256:4e569d37c0b93893f660946f9b00a442b1172b1c4ba86338a3a1af3937ed62b5"
  "axllent/mailpit:v1.34.0 axllent/mailpit@sha256:23a2ef85bc50853ab3093645d1d64679afd8887e89da5e48a88940c172591a4e"
  "temporalio/admin-tools:1.32.2 temporalio/admin-tools@sha256:4a95866efba29d7e17ab012df5232795e8b0ad0f7d5f9d1ec4df321f7792a754"
)

for entry in "${images[@]}"; do
  name=${entry% *}
  src=${entry#* }
  for attempt in 1 2 3 4; do
    if docker pull --quiet "$MIRROR/$src" >/dev/null; then
      break
    fi
    if [ "$attempt" = 4 ]; then
      echo "could not pull $MIRROR/$src" >&2
      exit 1
    fi
    sleep $((attempt * 20))
  done
  docker tag "$MIRROR/$src" "$name"
  echo "ready: $name (from $MIRROR, pinned)"
done
