#!/usr/bin/env bash
# The desktop and phone web against a base build (origin/main by default), pixel for pixel
# (e2e/forms.spec.ts). The base is built in a temporary worktree; its pictures stay in
# e2e/forms.spec.ts-snapshots, which is not committed. Run it through the build slot.
set -euo pipefail
cd "$(dirname "$0")/.."
base="${1:-origin/main}"
here="$(pwd)"
repo="$(git rev-parse --show-toplevel)"
tmp="$(mktemp -d)"
trap 'git -C "$repo" worktree remove --force "$tmp/base" >/dev/null 2>&1 || true; rm -rf "$tmp"' EXIT

echo "Building $base"
git -C "$repo" worktree add --detach "$tmp/base" "$base" >/dev/null
(cd "$tmp/base/apps/web" && bun install --frozen-lockfile >/dev/null && bun run build >/dev/null)

echo "Pictures of $base"
rm -rf dist e2e/forms.spec.ts-snapshots
cp -R "$tmp/base/apps/web/dist" dist
TRACKLET_FORMS_DIFF=1 TRACKLET_E2E_DIST=base bunx playwright test forms.spec.ts --update-snapshots

echo "Comparing this branch"
bun run build >/dev/null
TRACKLET_FORMS_DIFF=1 TRACKLET_E2E_DIST=branch bunx playwright test forms.spec.ts
echo "Same pixels as $base"
