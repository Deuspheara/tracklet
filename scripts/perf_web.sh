#!/usr/bin/env bash
# Latency, bytes and database statements of the web API on a small and a large seeded workspace
# (perf/README.md). Needs `just up`. Each size has a database of its own, which is erased.
set -euo pipefail
cd "$(dirname "$0")/.."
port="${PERF_PORT:-8096}"
# A database further away than this machine's: DB_ROUND_TRIP_MS=2 scripts/perf_web.sh
db_port=5432
proxy=""
if [ -n "${DB_ROUND_TRIP_MS:-}" ]; then
  db_port=15432
  python3 -I scripts/delay_proxy.py "$db_port" 127.0.0.1:5432 "$DB_ROUND_TRIP_MS" &
  proxy=$!
fi
server=""
trap 'kill $server $proxy 2>/dev/null || true' EXIT
cargo build -q --release -p server -p seed -p bench
for size in small large; do
  case "$size" in
    small) issues=600 comments=500 ;;
    large) issues=10000 comments=3000 ;;
  esac
  db="tracklet_perf_${size}"
  url="postgres://tracklet:tracklet@localhost:5432/${db}"
  docker compose exec -T postgres psql -U tracklet -d postgres -qc "DROP DATABASE IF EXISTS ${db} WITH (FORCE)" -c "CREATE DATABASE ${db}"
  DATABASE_URL="$url" target/release/seed --reset --issues "$issues" --comments "$comments" --out "target/perf-${size}.json" >/dev/null
  DATABASE_URL="postgres://tracklet:tracklet@127.0.0.1:${db_port}/${db}" DEV_AUTH=1 BIND_ADDR="127.0.0.1:${port}" PUBLIC_URL="http://127.0.0.1:${port}" \
    RATE_LIMIT_PER_SEC=100000 RUST_LOG=error target/release/server >"target/perf-${size}.log" 2>&1 &
  server=$!
  for _ in $(seq 1 600); do
    curl -fsS "http://127.0.0.1:${port}/healthz" >/dev/null 2>&1 && break
    kill -0 "$server" 2>/dev/null || { echo "server stopped: target/perf-${size}.log" >&2; exit 1; }
    sleep 0.2
  done
  printf '\n## %s workspace: %s issues, %s comments\n\n' "$size" "$issues" "$comments"
  target/release/bench --url "http://127.0.0.1:${port}" web --budgets perf/web-budgets.json "$@"
  kill "$server"
  wait "$server" 2>/dev/null || true
  server=""
done
