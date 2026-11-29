#!/usr/bin/env bash
# Popovers go through ui::anchored_popover. Fails when a screen file that builds a popover
# (popover_shell / popover_enter) also positions with `.absolute()` or uses the old helpers.
# ALLOW lists files whose `.absolute()` is not popover positioning (backdrop layers, row decorations).
set -euo pipefail
cd "$(dirname "$0")/.."
ALLOW="screens/filters/layout.rs screens/filters/filter_bar.rs screens/settings/members/rows.rs screens/settings/labels/rows.rs"
fail=0
while IFS= read -r f; do
  rel="${f#crates/desktop/src/}"
  case " $ALLOW " in *" $rel "*) continue;; esac
  if grep -q '\.absolute()' "$f"; then
    echo "lint_popovers: $f builds a popover and uses .absolute(); use ui::anchored_popover"
    fail=1
  fi
done < <(grep -rlE 'popover_shell\(|popover_enter\(' crates/desktop/src/screens || true)
if grep -rnE 'popover_enter\(|ui::below\(|[^_]below\(' crates/desktop/src/screens | grep -v 'screens/filters' ; then
  echo "lint_popovers: popover_enter/below outside the primitive"; fail=1
fi
exit $fail
