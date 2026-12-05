#!/usr/bin/env bash
# Waits until a job of this workflow run has uploaded an artifact, so a job can get ready beside
# the one that makes it instead of after it. Fails as soon as that job ends without it.
# Needs GH_TOKEN (actions: read), GITHUB_REPOSITORY and GITHUB_RUN_ID, as in a workflow.
# Usage: scripts/ci/wait_for_artifact.sh <artifact> <job name>
set -euo pipefail
artifact=$1 job=$2
api=repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID
started=$SECONDS
while :; do
  found=$(gh api "$api/artifacts?name=$artifact" --jq '.total_count' 2>/dev/null || echo 0)
  if [ "$found" -gt 0 ]; then
    echo "$artifact is there after $((SECONDS - started)) s"
    exit 0
  fi
  ended=$(gh api "$api/jobs?per_page=100" --jq ".jobs[] | select(.name == \"$job\") | .conclusion // empty" 2>/dev/null || true)
  if [ -n "$ended" ]; then
    # The upload is the job's last step: look once more, then give up.
    sleep 3
    found=$(gh api "$api/artifacts?name=$artifact" --jq '.total_count' 2>/dev/null || echo 0)
    [ "$found" -gt 0 ] && exit 0
    echo "::error::$job ended ($ended) without $artifact"
    exit 1
  fi
  sleep 5
done
