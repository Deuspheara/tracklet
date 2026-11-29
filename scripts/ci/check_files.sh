#!/usr/bin/env bash
# Keep the history small: no tracked file over 1 MB and no video.
set -euo pipefail
cd "$(dirname "$0")/../.."
bad=0
while IFS= read -r -d '' f; do
  [ -f "$f" ] || continue
  size=$(wc -c <"$f")
  case $f in
    *.mp4 | *.mov | *.webm) echo "video file: $f"; bad=1 ;;
  esac
  case $f in
    Cargo.lock | apps/web/openapi.json) ;;
    *) [ "$size" -le 1048576 ] || { echo "over 1 MB ($size bytes): $f"; bad=1; } ;;
  esac
done < <(git ls-files -z)
exit $bad
