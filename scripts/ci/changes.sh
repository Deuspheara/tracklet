#!/usr/bin/env bash
# Which parts of the repository a change touches, so CI runs only their jobs. Prints `name=true|false`
# lines (server, desktop, web, web_app, mobile, deps, connectors). Without a usable base, everything
# is true. `web` runs the browser tests; `web_app` says the web app itself changed (all of them run),
# not only what it talks to (a part of them).
# Usage: scripts/ci/changes.sh <base commit>     or, to test the rules: ... --files < list-of-paths
set -euo pipefail
cd "$(dirname "$0")/../.."
server=false desktop=false web=false web_app=false mobile=false deps=false connectors=false
all() { server=true desktop=true web=true web_app=true mobile=true deps=true connectors=true; }
if [ "${1:-}" = --files ]; then
  files=$(cat)
elif [ -n "${1:-}" ] && git cat-file -e "$1^{commit}" 2>/dev/null; then
  files=$(git diff --name-only --no-renames "$1" HEAD)
else
  files=
  all
fi
while IFS= read -r f; do
  [ -n "$f" ] || continue
  # What the phone apps are generated from or checked against.
  case $f in
    apps/web/openapi.json | assets/* | crates/ui/src/theme.rs | crates/model/src/entities.rs | \
      crates/server/src/web/issues/display.rs | crates/telemetry/tests/scrub_cases.json | justfile) \
      mobile=true ;;
  esac
  # The automation packages, and what they are tested against: the public API and the server.
  case $f in
    apps/automations/* | scripts/connectors_test.sh | docs/api/v1.openapi.json | crates/server/* | \
      migrations/*) connectors=true ;;
  esac
  # The web app's keys are generated from the desktop's, and the phones' are checked against them.
  case $f in
    crates/desktop/keymap.default.json) web=true web_app=true mobile=true ;;
  esac
  case $f in
    .github/* | scripts/ci/*) all ;;
    Cargo.toml | Cargo.lock | .cargo/*) server=true desktop=true web=true web_app=true deps=true ;;
    deny.toml) deps=true ;;
    apps/web/openapi.json) server=true web=true web_app=true ;;
    apps/web/*) web=true web_app=true ;;
    # Translations, written into each app by a generator.
    i18n/*) web=true web_app=true ;;
    apps/mobile/*) mobile=true ;;
    crates/ui/* | crates/desktop/* | crates/store_web/*) desktop=true ;;
    crates/store_sqlite/*) server=true desktop=true ;;
    # Shared by the server and the desktop app.
    crates/model/* | crates/protocol/* | crates/rules/* | crates/sync_client/* | crates/telemetry/*)
      server=true desktop=true web=true web_app=true ;;
    crates/server/* | crates/sync_server/* | crates/mcp/* | crates/tools/* | crates/connectors/* | \
      crates/bus/* | crates/seed/* | migrations/* | .sqlx/*) server=true web=true ;;
    crates/*) server=true desktop=true ;;
    docker-compose.yml) server=true web=true ;;
    assets/* | web/* | scripts/lint_* | scripts/test_parallel.py | scripts/web_build.sh | \
      scripts/qa_sweep.sh) desktop=true ;;
  esac
done <<<"$files"
printf '%s=%s\n' server "$server" desktop "$desktop" web "$web" web_app "$web_app" mobile "$mobile" deps "$deps" \
  connectors "$connectors"
