#!/usr/bin/env bash
# Motion lint: screens must use the motion helpers (docs/CODE_STRUCTURE.md).
#  1. `.hover(|x| x.bg(..))` is instant: use `.hover_bg(color, radius)` (ui::HoverBgExt) or `hover_fade`.
#  2. `.tooltip(tip(..))` skips the tooltip group delay: use `.tooltip_with_shortcut(label, shortcut)`.
# Exceptions: one path per line in scripts/lint_motion.allow (lines starting with # are comments).
set -u
cd "$(dirname "$0")/.."
allow=scripts/lint_motion.allow
bad=0
check() { # pattern message
  while IFS= read -r hit; do
    f=${hit%%:*}
    grep -qxF "$f" "$allow" 2>/dev/null && continue
    echo "$2: $hit"; bad=1
  done < <(grep -rnE "$1" crates/desktop/src/screens --include='*.rs')
}
check '\.hover\(\|[a-z]+\| [a-z]+\.([a-z_]+\(.*\)\.)?bg\(' "raw hover background (use hover_bg / hover_fade)"
check '\.tooltip\(tip\(' "raw tooltip (use tooltip_with_shortcut)"
exit $bad
