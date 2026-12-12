#!/usr/bin/env bash
# Structure lint for the backend crates (see docs/CODE_STRUCTURE.md, "Server"):
# - a Rust file has at most MAX lines (tests included), unless scripts/structure_exceptions.txt
#   lists it with a ceiling; the list only shrinks;
# - no module is named misc, utils, util, helpers or *_parts;
# - the layers hold (scripts/lint_server_layers.py).
set -u
cd "$(dirname "$0")/.."
MAX=${MAX_LINES:-600}
LIST=scripts/structure_exceptions.txt
SCOPE="server sync_server worker mcp connectors model protocol bus telemetry rules sync_client"
bad=0
ceiling() { grep -v '^#' "$LIST" | awk -v f="$1" '$1==f{print $2}'; }
for c in $SCOPE; do
  while IFS= read -r f; do
    n=$(wc -l < "$f" | tr -d " ")
    cap=$(ceiling "$f")
    if [ -z "$cap" ]; then
      [ "$n" -gt "$MAX" ] && { echo "too long ($n > $MAX): $f (split it by subject)"; bad=1; }
    elif [ "$n" -le "$MAX" ]; then
      echo "fits again ($n lines): remove $f from $LIST"; bad=1
    elif [ "$n" -gt "$cap" ]; then
      echo "grew past its ceiling ($n > $cap): $f"; bad=1
    elif [ "$n" -lt "$cap" ]; then
      echo "note: $f shrank to $n lines; lower its ceiling in $LIST (not an error)"
    fi
  done < <(find "crates/$c" -name '*.rs' -not -path '*/target/*')
  for f in $(find "crates/$c/src" \( -name misc.rs -o -name utils.rs -o -name util.rs -o -name helpers.rs -o -name '*_parts.rs' \)); do
    echo "banned module name: $f"; bad=1
  done
done
# A listed file must still exist.
while read -r f cap; do
  [ -f "$f" ] || { echo "listed but gone: remove $f from $LIST"; bad=1; }
done < <(grep -v '^#' "$LIST" | grep -v '^$')
python3 -I scripts/lint_server_layers.py || bad=1
exit $bad
