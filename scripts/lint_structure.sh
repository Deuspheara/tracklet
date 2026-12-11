#!/usr/bin/env bash
# Structure lint: file size, banned module names, missing //! headers (see docs/CODE_STRUCTURE.md).
set -u
cd "$(dirname "$0")/.."
MAX=${MAX_LINES:-600}
bad=0
while IFS= read -r f; do
  case "$f" in *assets_gen.rs|*/assets/gen.rs|*/i18n/messages_gen.rs) continue;; esac
  n=$(wc -l < "$f")
  if [ "$n" -gt "$MAX" ]; then echo "too long ($n > $MAX): $f"; bad=1; fi
  head -c 3 "$f" | grep -q '//!' || { echo "missing //! header: $f"; bad=1; }
done < <(find crates/ui/src crates/desktop/src -name '*.rs')
for f in $(find crates/ui/src crates/desktop/src -name '*.rs'); do
  case "$(basename "$f")" in *_parts.rs|misc.rs|utils.rs|util.rs|helpers.rs) echo "banned module name: $f"; bad=1;; esac
done
# The foundation stays behind our components (ADR 0019).
if grep -rln 'gpui_base' crates/*/src | grep -v '^crates/ui/'; then
  echo "only crates/ui may use gpui-base (re-export from ui what screens need)"; bad=1
fi
# The browser build: std's clock panics there (ADR 0020). Qualified and imported uses both count.
if grep -rnE 'std::time::(Instant|SystemTime)|use std::time::\{[^}]*(Instant|SystemTime)' \
  crates/ui/src crates/desktop/src crates/model/src; then
  echo "use web_time::{Instant, SystemTime}: std's clock panics in a browser"; bad=1
fi
# The backend crates: file size with a shrinking exception list, banned module names.
scripts/lint_server_structure.sh || bad=1
exit $bad
