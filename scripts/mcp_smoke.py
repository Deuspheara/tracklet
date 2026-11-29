#!/usr/bin/env python3
"""Drive tracklet-mcp over stdio like an MCP client: list tools, list delegated issues, move one."""
import json, os, subprocess, sys

seed = json.load(open(os.environ.get("SEED_FILE", ".seed.json")))
agent = seed["agents"][0]
env = dict(os.environ, TRACKLET_TOKEN=agent["token"], TRACKLET_WORKSPACE=seed["workspace_id"])
p = subprocess.Popen([os.environ.get("MCP_BIN", "target/release/tracklet-mcp")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env, text=True)
_id = 0

def rpc(method, params=None, notify=False):
    global _id
    msg = {"jsonrpc": "2.0", "method": method, "params": params or {}}
    if not notify:
        _id += 1
        msg["id"] = _id
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    if notify:
        return None
    while True:
        line = p.stdout.readline()
        if not line:
            raise SystemExit("mcp server closed")
        r = json.loads(line)
        if r.get("id") == _id:
            return r

def call(name, args=None):
    r = rpc("tools/call", {"name": name, "arguments": args or {}})
    if "error" in r:
        return {"error": r["error"]}
    res = r["result"]
    text = "".join(c.get("text", "") for c in res.get("content", []))
    try:
        return json.loads(text)
    except Exception:
        return text

r = rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
print("server:", r["result"]["serverInfo"]["name"])
rpc("notifications/initialized", notify=True)
tools = [t["name"] for t in rpc("tools/list")["result"]["tools"]]
print("tools:", ", ".join(tools))
delegated = call("list_my_delegated_issues")["issues"]
print(f"delegated to {agent['name']}: {len(delegated)}")
if delegated:
    i = delegated[0]
    print("first:", i["identifier"], "-", i["title"], "|", i["state"]["name"])
    moved = call("move_state", {"issue": i["identifier"], "state": "In Progress"})
    print("moved ->", moved["state"]["name"])
    print("comment ->", call("comment", {"issue": i["identifier"], "body": "Picked up by the agent via MCP."}))
created = call("create_issue", {"team": seed["teams"][0]["key"], "title": "Created through MCP", "delegate_agent_id": agent["agent_id"]})
print("created", created["identifier"])
p.terminate()
