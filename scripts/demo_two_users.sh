#!/usr/bin/env bash
# Two desktop windows as different users against the seeded demo workspace.
# Needs: `just up && just migrate && just seed && just server` running.
set -euo pipefail
cargo build --release -p desktop
TRACKLET_PROFILE=ada  TRACKLET_EMAIL=ada0@demo.test  ./target/release/tracklet &
TRACKLET_PROFILE=alan TRACKLET_EMAIL=alan1@demo.test ./target/release/tracklet &
echo "Edit in one window; the other updates live. Offline demo: point one at the proxy:"
echo "  TRACKLET_URL=http://localhost:18080 TRACKLET_PROFILE=alan ... then disable it: curl -XPOST localhost:8474/proxies/tracklet -d '{\"enabled\":false}'"
wait
