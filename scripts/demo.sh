#!/usr/bin/env bash
# The whole demo in one command: Docker, the server on 127.0.0.1:8080, demo data the first time,
# then the app, already signed in as the demo owner. The server keeps running after the app closes.
# Usage: scripts/demo.sh [app|up|stop]
set -euo pipefail
cd "$(dirname "$0")/.."
URL=http://localhost:8080
DB_URL=postgres://tracklet:tracklet@localhost:5432/tracklet
DIR=target/demo
BIN="$DIR/tracklet-demo-server"
PID="$DIR/server.pid"

running() { [ -f "$PID" ] && ps -p "$(cat "$PID")" -o command= 2>/dev/null | grep -q tracklet-demo-server; }
healthy() { curl -sf -m 2 -o /dev/null "$URL/healthz"; }
nap() { perl -e 'select(undef,undef,undef,0.5)'; }

stop() {
  if running; then kill "$(cat "$PID")"; echo "demo server stopped"; else echo "demo server not running"; fi
  rm -f "$PID"
}

docker_up() {
  if ! docker info >/dev/null 2>&1; then
    echo "starting Docker in the background..."
    open -g -j -a Docker
    for _ in $(seq 1 240); do docker info >/dev/null 2>&1 && break; nap; done
  fi
  docker compose up -d --wait postgres minio >/dev/null
  docker compose up minio-init >/dev/null 2>&1
}

# Seeds an empty database only; never resets one that has data.
seed_if_empty() {
  local count
  count=$(docker compose exec -T postgres psql -U tracklet -d tracklet -tAc \
    "SELECT count(*) FROM workspaces_index" </dev/null 2>/dev/null || echo 0)
  [ "$count" != 0 ] && return
  echo "first run: creating the demo data (10,000 issues)..."
  DATABASE_URL="$DB_URL" cargo run -q --release -p seed
}

up() {
  docker_up
  # A server started another way (`just server`) is used as it is.
  if healthy && ! running; then echo "using the server already at $URL"; return; fi
  cargo build -q --release -p server
  if running; then
    cmp -s target/release/server "$BIN" && healthy && { echo "demo server running at $URL"; return; }
    stop
    for _ in $(seq 1 20); do healthy || break; nap; done
  fi
  seed_if_empty
  mkdir -p "$DIR"
  cp target/release/server "$BIN.new" && mv "$BIN.new" "$BIN"
  # Local only: dev sign-in has no password, so the server must never listen on the network.
  env -u NATS_URL DEV_AUTH=1 BIND_ADDR=127.0.0.1:8080 PUBLIC_URL="$URL" DATABASE_URL="$DB_URL" \
    S3_ENDPOINT=http://localhost:9000 S3_ACCESS_KEY=minioadmin S3_SECRET_KEY=minioadmin S3_BUCKET=tracklet \
    nohup "$BIN" >"$DIR/server.log" 2>&1 </dev/null &
  echo $! >"$PID"
  for _ in $(seq 1 120); do
    healthy && { echo "demo server running at $URL"; return; }
    running || break
    nap
  done
  echo "the demo server did not start; see $DIR/server.log" >&2
  exit 1
}

case "${1:-app}" in
  app)
    up
    echo "building and opening the app..."
    TRACKLET_URL="$URL" TRACKLET_EMAIL=ada0@demo.test TRACKLET_PROFILE=demo \
      exec cargo run -q --release -p desktop ;;
  up) up ;;
  stop) stop ;;
  *) echo "usage: scripts/demo.sh [app|up|stop]" >&2; exit 1 ;;
esac
