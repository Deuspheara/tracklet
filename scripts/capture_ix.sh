#!/usr/bin/env bash
# usage: capture_ix.sh [binary]   Interaction-state captures (offscreen, no focus): target/captures/ix-<route>-<state>-<theme>.png
set -uo pipefail
cd "$(dirname "$0")/.."
bin=${1:-${CARGO_TARGET_DIR:-target}/release/tracklet}
export TRACKLET_FIXED_NOW_MS=1750075200000
fail=0
cap() { # route state fixture name
  for th in dark light; do
    "$bin" --capture "target/captures/ix-$1-$4-$th.png" --route "$1" --theme "$th" --size 1440x900 --fixture "$3" --state "$2" 2>&1 | grep -E "FAILED|unknown" && fail=1
  done
}
cap team hover:row-2 list-ref hover-row
cap team hover:nav-inbox list-ref hover-nav
cap team hover:tab-active list-ref hover-tab
cap team hover:create-btn list-ref hover-create
cap team pressed:create-btn list-ref pressed-create
cap team pressed:row-1 list-ref pressed-row
cap team focus:tab-1 list-ref focus-tab1
cap team menu-open list-ref menu-open
cap issue hover:nav-inbox detail-ref hover-nav
cap board hover:card-1-0 board-light-4col hover-card
cap board dragging board-light-4col dragging
cap inbox hover:inbox-row-2 inbox-ref hover-row
cap inbox hover:nav-my inbox-ref hover-nav
cap settings-preferences focus:tab-2 settings-ref focus
cap create hover:chip-priority create-dark hover-chip
cap create pressed:chip-status create-dark pressed-chip
exit $fail
