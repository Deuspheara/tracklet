#!/usr/bin/env bash
# Render every popover open state (dark by default) into target/captures/popover-<state>.png.
# Usage: scripts/capture_popovers.sh [dark|light] [WxH]
set -euo pipefail
cd "$(dirname "$0")/.."
export TRACKLET_FIXED_NOW_MS=1750075200000
THEME="${1:-dark}"
SIZE="${2:-1440x900}"
cargo build -q --release -p desktop
BIN=${CARGO_TARGET_DIR:-target}/release/tracklet
OUT=target/captures
mkdir -p "$OUT"
STATES="project-lead project-members project-teams relation parent assignee-detail assignee-list status-list date-detail filter-submenu display ctx-bottom ctx-corner ctx-submenu switcher inbox-snooze inbox-display cycle-menu projects-zoom projects-filter entity-menu settings-select project-status slash-composer mention-description"
fail=0
for s in $STATES; do
  $BIN --capture "$OUT/popover-$s-$THEME.png" --route popover --state "$s" --theme "$THEME" --size "$SIZE" 2>/dev/null || { echo "FAILED $s"; fail=1; }
done
exit $fail
