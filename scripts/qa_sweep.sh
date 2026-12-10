#!/usr/bin/env bash
# Visual layout QA sweep: every route/state x size x theme -> target/qa/<name>-<size>-<theme>.png
# plus one contact sheet per route in target/qa/sheets/<name>.png (ImageMagick montage).
# Usage: scripts/qa_sweep.sh [name-filter-regex]   (env: SIZES, THEMES, JOBS, SCALE)
set -uo pipefail
cd "$(dirname "$0")/.."
export TRACKLET_FIXED_NOW_MS=1750075200000
cargo build -q --release -p desktop
BIN=${CARGO_TARGET_DIR:-target}/release/tracklet
OUT=target/qa
SIZES=${SIZES:-"1440x900 1100x700 960x600"}
THEMES=${THEMES:-"dark light"}
JOBS=${JOBS:-4}
SCALE=${SCALE:-1}
FILTER=${1:-.}
mkdir -p "$OUT/sheets"
# name|route|state|fixture
CASES='team|team||default
board|board||default
board-kbd|board|board-kbd|default
board-drag|board|dragging|default
board-chips|board|filter-chips|default
inbox|inbox||default
inbox-selected|inbox|selected|default
inbox-menu-filter|inbox|menu-filter|default
inbox-menu-display|inbox|menu-display|default
inbox-snooze|inbox|selected+menu-snooze|default
my-issues|my-issues||default
my-created|my-issues|tab-created|default
my-subscribed|my-issues|tab-subscribed|default
my-activity|my-issues|tab-activity|default
projects|projects||default
projects-timeline|projects|timeline-month|default
projects-timeline-week|projects|timeline-week|default
projects-timeline-quarter|projects|timeline-quarter|default
projects-timeline-year|projects|timeline-year|default
projects-filter-menu|projects|filter-menu|default
projects-display-menu|projects|display-menu|default
project-create|project-create||default
project-edit|project-edit||default
cycles|cycles||default
cycles-menu|cycles|menu|default
cycle-create|cycle-create||default
rollover|rollover||default
cycle-detail|cycle-detail||default
cycle-add-issues|cycle-detail|add-issues|default
cycle-automation|cycle-detail|automation|default
project-overview|project-detail||default
project-issues|project-detail|issues|default
project-issues-filtered|project-detail|issues-filtered|default
project-milestones|project-detail|milestones|default
project-updates|project-detail|updates|default
project-people|project-detail|people|default
initiatives|initiatives||default
initiatives-menu|initiatives|menu|default
initiatives-empty|initiatives|empty|default
initiative-create|initiatives|create|default
initiative-page|initiative||default
initiative-projects-menu|initiative|projects-menu|default
initiative-status-menu|initiative|status-menu|default
initiative-owner-menu|initiative|owner-menu|default
initiative-more-menu|initiative|more-menu|default
initiative-no-projects|initiative|empty|default
initiative-deleted|initiative|deleted|default
initiative-edit|initiative|edit|default
initiative-update|initiative|update|default
initiative-project-menu|initiative-project|menu|default
issue|issue||default
issue-rich|issue|rich|default
issue-relations|issue|relations|default
issue-sub-composer|issue|sub-composer|default
issue-menu|issue|issue-menu|default
issue-comments|issue|comments|default
issue-reactions|issue|reactions|default
issue-reaction-picker|issue|reaction-picker|default
issue-reaction-search|issue|reaction-search|default
issue-date|issue|date-picker|default
issue-date-typed|issue|date-picker-typed|default
issue-estimate|issue|estimate-picker|default
issue-focus|issue|focus:tab-5|default
create|create||default
create-filled|create|create-props|default
create-picker-assignee|create|create-picker-assignee|default
create-picker-label|create|create-picker-label|default
picker-status|team|picker-status|default
picker-assignee|team|picker-assignee|default
picker-label|team|picker-label|default
pop-relation|popover|relation|default
pop-parent|popover|parent|default
pop-slash|popover|slash-composer|default
pop-mention|popover|mention-description|default
pop-project-members|popover|project-members|default
pop-project-lead|popover|project-lead|default
pop-ctx-bottom|popover|ctx-bottom|default
pop-ctx-corner|popover|ctx-corner|default
pop-ctx-submenu|popover|ctx-submenu|default
pop-filter-submenu|popover|filter-submenu|default
pop-display|popover|display|default
pop-switcher|popover|switcher|default
pop-entity-menu|popover|entity-menu|default
pop-settings-select|popover|settings-select|default
filter-menu|team|filter-menu|default
filter-chips|team|filter-chips|default
filter-many|team|filter-many|default
filter-many-board|board|filter-many|default
filter-operator|team|filter-operator|default
toast-undo|team|toast-undo|default
bulk-bar|team|bulk-bar|default
peek|team|peek|default
sidebar-collapsed|team|sidebar-collapsed|default
sidebar-narrow|team|sidebar-narrow|default
favorites|team|favorites|default
invite-prompt|team|invite-link|default
focus-ring|team|focus:tab-4|default
save-view|save-view||default
saved-view|saved-view||default
saved-view-unsaved|saved-view|unsaved|default
saved-view-board|saved-view|board|default
saved-view-crowded|saved-view|crowded|default
views|views|views|default
views-empty|views||default
team-views|team-views|views|default
team-projects|team-projects||default
team-cycles|team-cycles||default
nav-more|nav-more||default
project-switcher|project-switcher||default
palette|palette||default
onboarding-command|palette|onboarding-palette|default
search|search||default
search-ops|search|ops|default
search-projects|search|projects|default
search-documents|search|documents|default
search-recent|search-recent||default
search-empty|search-empty||default
search-none|search-none||default
help|help||default
help-main|help-main||default
settings-workspace|settings-workspace||default
settings-teams|settings-teams||default
settings-team-states|settings-teams|team-states|default
settings-state-edit|settings-teams|state-edit|default
settings-team-new|settings-teams|team-new|default
settings-estimate|settings-teams|team-estimate|default
settings-members|settings-members||default
settings-members-menu|settings-members|members-menu|default
settings-invite|settings-members|invite|default
settings-invite-revoke|settings-members|invite-revoke|default
settings-invite-link|settings-members|invite-link|default
settings-labels|settings-labels||default
settings-labels-new|settings-labels|labels-new|default
settings-labels-menu|settings-labels|labels-menu|default
settings-label-delete|settings-labels|label-delete|default
settings-label-merge|settings-labels|label-merge|default
settings-account|settings-account||default
settings-preferences|settings-preferences||default
settings-tokens|settings-tokens||default
settings-token-new|settings-tokens|token-new|default
settings-token-revoke|settings-tokens|token-revoke|default
settings-tokens-empty|settings-tokens|tokens-empty|default
settings-tokens-error|settings-tokens|tokens-error|default
settings-notifications|settings-notifications||default
settings-github|settings-github||default
settings-github-local|settings-github|github-local|default
settings-github-off|settings-github|github-off|default
settings-github-unconfigured|settings-github|github-unconfigured|default
settings-github-secret|settings-github|github-secret|default
settings-github-menu|settings-github|github-menu|default
settings-github-disconnect|settings-github|github-disconnect|default
issue-github|issue|github|default
issue-github-activity|issue|github-activity|default
auth-landing|auth-landing||default
auth-email|auth-email|filled+error|default
auth-email-server|auth-email|server+banner|default
auth-code|auth-code|filled+resend|default
onboarding-join|onboarding-join||default
onboarding-join-error|onboarding-join|filled+error+banner|default
onboarding-welcome|onboarding-welcome||default
onboarding-workspace|onboarding-workspace|filled+error|default
onboarding-team|onboarding-team|filled|default
onboarding-invite|onboarding-invite|filled+error|default
onboarding-shortcuts|onboarding-shortcuts||default
onboarding-ready|onboarding-ready||default
empty-inbox|states-empty|inbox|states-empty
empty-my|states-empty|my|states-empty
empty-projects|states-empty|projects|states-empty
empty-cycles|states-empty|cycles|states-empty
empty-board|states-empty|board|states-empty
empty-search|states-empty|search|states-empty
offline|offline||default
offline-syncing|offline|syncing|default
stress-team|team||stress
stress-board|board||stress
stress-board-kbd|board|board-kbd|stress
stress-inbox|inbox||stress
stress-inbox-selected|inbox|selected|stress
stress-my-issues|my-issues||stress
stress-issue|issue||stress
stress-issue-reactions|issue|reactions|stress
stress-projects|projects||stress
stress-timeline|projects|timeline-month|stress
stress-project|project-detail||stress
stress-project-milestones|project-detail|milestones|stress
stress-cycles|cycles||stress
stress-cycle-detail|cycle-detail||stress
stress-filter-many|team|filter-many|stress
stress-saved-view|saved-view|crowded|stress
stress-toast|team|toast-undo|stress
stress-palette|palette||stress
stress-search|search||stress
stress-create|create|create-props|stress
stress-picker-label|team|picker-label|stress
stress-picker-assignee|team|picker-assignee|stress
stress-switcher|popover|switcher|stress
stress-ctx-submenu|popover|ctx-submenu|stress
stress-settings-members|settings-members||stress
stress-settings-teams|settings-teams||stress
stress-settings-labels|settings-labels||stress
stress-settings-tokens|settings-tokens||stress'
run_one() {
  IFS='|' read -r name route state fixture <<<"$1"
  size=$2; theme=$3
  args=(--capture "$OUT/$name-$size-$theme.png" --route "$route" --theme "$theme" --size "$size" --scale "$SCALE" --fixture "$fixture")
  [ -n "$state" ] && args+=(--state "$state")
  "$BIN" "${args[@]}" >/dev/null 2>&1 || echo "FAIL $name $size $theme"
}
export -f run_one; export BIN OUT SCALE
jobs=()
while IFS= read -r c; do
  name=${c%%|*}
  [[ $name =~ $FILTER ]] || continue
  for s in $SIZES; do for t in $THEMES; do jobs+=("$c;$s;$t"); done; done
done <<<"$CASES"
printf '%s\0' "${jobs[@]}" | xargs -0 -P "$JOBS" -I{} bash -c 'IFS=";" read -r c s t <<<"$1"; run_one "$c" "$s" "$t"' _ {}
# Contact sheets: rows = sizes, columns = themes.
while IFS= read -r c; do
  name=${c%%|*}
  [[ $name =~ $FILTER ]] || continue
  files=()
  for s in $SIZES; do for t in $THEMES; do f="$OUT/$name-$s-$t.png"; [ -f "$f" ] && files+=("$f"); done; done
  [ ${#files[@]} -gt 0 ] && montage "${files[@]}" -tile "$(echo $THEMES | wc -w | tr -d ' ')x" -geometry 900x560+6+6 -background '#444' "$OUT/sheets/$name.png"
done <<<"$CASES"
echo "qa sweep done: $OUT/sheets"
