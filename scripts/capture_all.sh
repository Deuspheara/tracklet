#!/usr/bin/env bash
# Render every route x theme (and key states) into target/captures/. Fails on blank captures.
set -euo pipefail
cd "$(dirname "$0")/.."
export TRACKLET_FIXED_NOW_MS=1750075200000
cargo build -q --release -p desktop
BIN=${CARGO_TARGET_DIR:-target}/release/tracklet
OUT=target/captures
mkdir -p "$OUT"
ROUTES="team board inbox my-issues projects cycles issue create palette components"
ROUTES="$ROUTES team-projects team-cycles team-views project-switcher nav-more"
ROUTES="$ROUTES initiatives initiative"
STATES="picker-status picker-assignee picker-priority picker-label multi-select views view-menu"
fail=0
for theme in dark light; do
  for r in $ROUTES; do
    $BIN --capture "$OUT/$r-$theme.png" --route "$r" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  for s in $STATES; do
    $BIN --capture "$OUT/team-$s-$theme.png" --route team --state "$s" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  for rs in initiatives:empty initiatives:menu initiative:projects-menu initiative:edit \
    initiative:empty initiative:deleted initiative-project:menu; do
    $BIN --capture "$OUT/${rs%%:*}-${rs#*:}-$theme.png" --route "${rs%%:*}" --state "${rs#*:}" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  # Insights beside a list (breakdown, segments, over time) and beside the other issue pages.
  for s in insights insights-segment insights-trend insights-estimate insights-leadtime insights-empty; do
    $BIN --capture "$OUT/team-$s-$theme.png" --route team --state "$s" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  for r in board my-issues project-detail cycle-detail saved-view; do
    $BIN --capture "$OUT/$r-insights-$theme.png" --route "$r" --state insights --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  # The views page with a view of each scope.
  $BIN --capture "$OUT/views-$theme.png" --route views --state views --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  # GitHub: its settings page and the links of an issue.
  for s in github github-local github-off github-unconfigured github-secret github-menu github-disconnect; do
    $BIN --capture "$OUT/settings-$s-$theme.png" --route settings-github --state "$s" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  for s in github github-activity; do
    $BIN --capture "$OUT/issue-$s-$theme.png" --route issue --state "$s" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  for r in auth-landing auth-email auth-code auth-link; do
    $BIN --capture "$OUT/$r-$theme.png" --route "$r" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
  $BIN --capture "$OUT/auth-code-error-$theme.png" --route auth-code --state filled+error+resend --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  for s in filled error; do
    $BIN --capture "$OUT/onboarding-join-$s-$theme.png" --route onboarding-join --state "$s" --theme "$theme" --size 1440x900 2>/dev/null || fail=1
  done
done
exit $fail
