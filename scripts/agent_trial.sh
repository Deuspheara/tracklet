#!/usr/bin/env bash
# Agents and the billing preview in the browser, with nothing real behind them: a stand-in model,
# a stand-in GitHub, made-up billing data. Needs `just up`. Ctrl-C stops everything.
set -euo pipefail
cd "$(dirname "$0")/.."
file="$PWD/target/agent-trial"
port="${PORT:-5174}"

docker compose up -d --wait temporal
set -a
# shellcheck disable=SC1091
[[ -f .env ]] && . ./.env
set +a
mkdir -p target
rm -f "$file"
TRIAL_FILE="$file" TEMPORAL_ADDRESS=127.0.0.1:7233 \
    cargo test -p worker --test agent_trial -- --ignored &
server=$!
# Removing the file lets the trial end by itself and take its worker and database with it.
trap 'rm -f "$file"; wait "$server" 2>/dev/null || true' EXIT
trap 'exit 130' INT TERM
until [[ -s "$file" ]]; do
    kill -0 "$server" 2>/dev/null || { echo "the trial server did not start" >&2; exit 1; }
    sleep 1
done

cat <<TEXT

Open http://127.0.0.1:$port/sign-in, enter ada@example.test, then "Sign in without a code".
  Agent:   /acme/agent             try: what is next? / create an issue / delete ENG-4 / link pull request #1 to ENG-2
  Billing: /acme/settings/billing  (preview, made-up data)
The model is a stand-in that follows those words. "expensive" reaches a limit; "slow" can be stopped.

TEXT
cd apps/web
VITE_BILLING_PREVIEW=1 TRACKLET_API="$(cat "$file")" \
    bunx vite --host 127.0.0.1 --port "$port" --strictPort --bypass-lock
