#!/usr/bin/env bash
# Installs the Tracklet MCP server for coding agents on this machine, outside the repository:
#   ~/.tracklet/bin/tracklet-mcp          the server (stdio)
#   ~/.tracklet/bin/tracklet-mcp-agent    runs it as one agent: tracklet-mcp-agent <name>
# which reads ~/.tracklet/agents/<name>.env (TRACKLET_URL, TRACKLET_TOKEN, TRACKLET_WORKSPACE;
# owner-only). Get a token on the server (deploy/README.md, "Coding agents"). Safe to re-run.
set -euo pipefail
cd "$(dirname "$0")/.."
home="$HOME/.tracklet"
(umask 077 && mkdir -p "$home/bin" "$home/agents")
SQLX_OFFLINE=true cargo build -q --release -p mcp
cp target/release/tracklet-mcp "$home/bin/tracklet-mcp.new"
mv "$home/bin/tracklet-mcp.new" "$home/bin/tracklet-mcp"
cat >"$home/bin/tracklet-mcp-agent" <<'SH'
#!/bin/sh
env="$HOME/.tracklet/agents/${1:?usage: tracklet-mcp-agent <agent name>}.env"
[ -f "$env" ] || { echo "tracklet-mcp-agent: $env is missing" >&2; exit 1; }
set -a
. "$env"
set +a
exec "$HOME/.tracklet/bin/tracklet-mcp"
SH
chmod 700 "$home/bin/tracklet-mcp-agent"
echo "installed $home/bin/tracklet-mcp and tracklet-mcp-agent"
