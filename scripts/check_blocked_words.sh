#!/usr/bin/env bash
# Fails when a word this project keeps out of public view appears. The list is not in the
# repository: one extended regular expression per line, from $BLOCKED_WORDS (CI secret) or
# ~/.config/tracklet/blocked-words. Without a list there is nothing to check.
# Files named in scripts/blocked_words.allow are exempt.
# Usage: check_blocked_words.sh                  every tracked file
#        check_blocked_words.sh --staged         what is about to be committed
#        check_blocked_words.sh --message FILE   a commit message
#        check_blocked_words.sh --range A..B     the messages of those commits
set -euo pipefail
cd "$(dirname "$0")/.."
list=${BLOCKED_WORDS:-$(cat "${XDG_CONFIG_HOME:-$HOME/.config}/tracklet/blocked-words" 2>/dev/null || true)}
patterns=$(printf '%s\n' "$list" | grep -vE '^[[:space:]]*(#|$)' || true)
if [ -z "$patterns" ]; then echo "blocked words: no list here, skipped"; exit 0; fi
file=$(mktemp)
trap 'rm -f "$file"' EXIT
printf '%s\n' "$patterns" >"$file"

exempt=()
while IFS= read -r p; do
  case $p in '' | '#'*) ;; *) exempt+=(":(exclude)$p") ;; esac
done <scripts/blocked_words.allow

# A message may name a service it imports from.
messages() { grep -viE 'import|connector' | grep -nE -f "$file" >&2; }
fail() { echo "blocked words found ($1)" >&2; exit 1; }
case ${1:-} in
  '') ! git grep -nIE -f "$file" -- . "${exempt[@]}" >&2 || fail files ;;
  --staged) ! git grep --cached -nIE -f "$file" -- . "${exempt[@]}" >&2 || fail files ;;
  --message) ! grep -v '^#' "$2" | messages || fail message ;;
  --range) ! git log --format=%B "$2" | messages || fail messages ;;
  *) sed -n '2,10p' "$0" >&2; exit 1 ;;
esac
