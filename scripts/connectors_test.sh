#!/usr/bin/env bash
# Tests of the automation connectors (apps/automations) against a real server: a scratch
# database, the server on a port of its own, then each package's tests. Needs `just up`, sqlx-cli,
# node 22+ and `npm install` in each package.
# Usage: scripts/connectors_test.sh zapier n8n
set -euo pipefail
cd "$(dirname "$0")/.."

DB=tracklet_connectors
PORT=${CONNECTORS_PORT:-8098}
export DATABASE_URL="postgres://tracklet:tracklet@localhost:5432/$DB"
LOG=${TMPDIR:-/tmp}/tracklet-connectors-server.log

export PATH="$HOME/.cargo/bin:$PATH"
sqlx database drop -y >/dev/null 2>&1 || true
sqlx database create
cargo build -q -p server
DEV_AUTH=1 BIND_ADDR=127.0.0.1:$PORT PUBLIC_URL=http://127.0.0.1:$PORT \
  SECRET_KEY=connectors-test-secret-key-0123456789abcdef WEBHOOK_ALLOW_PRIVATE=1 \
  AUTH_MAIL_PER_IP=1000 AUTH_VERIFY_PER_IP=1000 \
  target/debug/server >"$LOG" 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null || true' EXIT
for _ in $(seq 1 120); do
  curl -fsS "http://127.0.0.1:$PORT/healthz" >/dev/null 2>&1 && break
  kill -0 $SERVER 2>/dev/null || { echo "the server stopped:"; tail -20 "$LOG"; exit 1; }
  sleep 0.5
done
export TRACKLET_URL="http://127.0.0.1:$PORT"

# A platform's OAuth client, registered as an operator would (the secret is printed once).
export OAUTH_REDIRECT="https://platform.example.test/oauth/return/"
CLIENT=$(DEV_AUTH=1 BIND_ADDR=127.0.0.1:0 SECRET_KEY=connectors-test-secret-key-0123456789abcdef \
  target/debug/server --oauth-client "Connector test" "$OAUTH_REDIRECT" 2>/dev/null)
export OAUTH_CLIENT_ID=$(printf '%s\n' "$CLIENT" | sed -n 's/^OAUTH_CLIENT_ID=//p')
export OAUTH_CLIENT_SECRET=$(printf '%s\n' "$CLIENT" | sed -n 's/^OAUTH_CLIENT_SECRET=//p')
test -n "$OAUTH_CLIENT_ID" && test -n "$OAUTH_CLIENT_SECRET"

status=0
for pkg in "$@"; do
  echo "== $pkg"
  (cd "apps/automations/$pkg" && npm test) || status=1
done
exit $status
