#!/usr/bin/env bash
# Duplicate element id and unnamed control guard. A clickable element that a screen reader cannot
# name is reported too (give it a role and a name, `ui::Pressable`, or mark it `silent`).
#
# Duplicate element id guard. Two elements painted in one frame with the same GPUI element id share
# their click / hover / scroll state, so clicks are silently dropped. GPUI does not report this, so
# this script runs the desktop and ui tests against a copy of the pinned GPUI that does: every
# painted element id is remembered for the frame and a second use is written to a report.
#
# Works on a copy of the working tree under target/id-audit (the tree, Cargo.lock and the normal
# build are never touched). First run compiles everything once; later runs are incremental.
# Usage: scripts/check_element_ids.sh [test name filter]
# The tests run in several processes (scripts/test_parallel.py): this is also the desktop and ui
# test run, no need to run them a second time.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
dir="$root/target/id-audit"
report="$dir/duplicates.txt"
mkdir -p "$dir"

# This machine's platform only: offline, the crates of other platforms may never have been fetched.
host="$(rustc -vV | sed -n 's/^host: //p')"
src="$(cargo metadata --format-version 1 --locked --offline --filter-platform "$host" | python3 -I -c '
import json, os, sys
meta = json.load(sys.stdin)
print(next(os.path.dirname(p["manifest_path"]) for p in meta["packages"] if p["name"] == "gpui-pre"))
')"

rsync -a --delete "$src/" "$dir/gpui-pre/"
python3 -I scripts/patch_gpui_id_audit.py "$dir/gpui-pre"

rsync -a --delete --exclude /target --exclude /.git \
    --exclude /data "$root/" "$dir/ws/"
printf '\n[patch.crates-io]\ngpui-pre = { path = "../gpui-pre" }\n' >>"$dir/ws/Cargo.toml"

silent="$dir/silent.txt"
rm -f "$report" "$silent"
status=0
(cd "$dir/ws" && GPUI_ID_AUDIT="$report" GPUI_ROLE_AUDIT="$silent" CARGO_TARGET_DIR="$dir/target" \
    python3 -I scripts/test_parallel.py --filter "${1:-}" --offline -p desktop -p ui) || status=$?

if [[ -s "$silent" ]]; then
    echo
    echo "Clickable elements a screen reader cannot read (built at, what is missing):"
    sed "s|^.*/id-audit/ws/||" "$silent" | sort -u
    exit 1
fi
if [[ -s "$report" ]]; then
    echo
    echo "Duplicate element ids (element id path @ where the element was built):"
    sort "$report" | uniq -c | sort -rn
    exit 1
fi
if [[ $status -ne 0 ]]; then
    echo "check_element_ids: the tests failed, so the audit is incomplete" >&2
    exit "$status"
fi
echo "check_element_ids: no duplicate element ids, every clickable element is named"
