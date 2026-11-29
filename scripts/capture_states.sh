#!/usr/bin/env bash
# Dark+light captures of the search, help, empty and offline states (target/captures/<name>-<theme>.png).
set -euo pipefail
cd "$(dirname "$0")/.."
export TRACKLET_FIXED_NOW_MS=1750075200000
bin=${CARGO_TARGET_DIR:-target}/release/tracklet
cap() { # name theme route fixture [state]
  local args=(--capture "target/captures/$1-$2.png" --route "$3" --fixture "$4" --theme "$2" --size 1440x900)
  [ -n "${5:-}" ] && args+=(--state "$5")
  "$bin" "${args[@]}" 2>&1 | grep -E "FAILED|unknown" || true
}
for th in dark light; do
  for st in all active backlog filtered inbox my my-created projects cycles board search; do
    cap "states-empty-$st" $th states-empty states-empty "$st"
  done
  for st in offline reconnecting syncing synced; do cap "offline-$st" $th offline list-ref "$st"; done
  cap search $th search search-ref results
  cap search-none $th search search-ref none
  cap search-recent $th search-recent search-ref
  cap search-empty $th search-empty search-ref
  cap help $th help search-ref
  cap help-main $th help-main search-ref
done
