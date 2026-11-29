#!/usr/bin/env python3
"""Checks a running monitoring stack, from the machine it runs on. Reads only.

    python3 -I monitoring/check.py [path/to/.env]        (default: deploy/.env)

Prometheus's targets are all up, Grafana refuses strangers, its data sources answer, every
dashboard query is run and the empty ones are listed, the alert rules evaluate, logs arrive in
Loki and traces in Jaeger. Exits 1 if something is broken; empty panels are only listed.
Standard library only.
"""
import base64
import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ENV = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "deploy", ".env")
SETTINGS = {}
with open(ENV) as f:
    for line in f:
        if "=" in line and not line.startswith("#"):
            key, value = line.rstrip("\n").split("=", 1)
            SETTINGS[key] = value.strip("'\"")

PROMETHEUS = "http://127.0.0.1:%s" % SETTINGS.get("PROMETHEUS_PORT", "9090")
GRAFANA = "http://127.0.0.1:%s" % SETTINGS.get("GRAFANA_PORT", "3300")
JAEGER = "http://127.0.0.1:%s" % SETTINGS.get("JAEGER_PORT", "16686")
LOGIN = base64.b64encode(
    ("%s:%s" % (SETTINGS.get("GRAFANA_ADMIN_USER", "admin"),
                SETTINGS.get("GRAFANA_ADMIN_PASSWORD", ""))).encode()
).decode()

failures = []


def check(good, what, detail=""):
    print("  %s %s%s" % ("ok  " if good else "FAIL", what, (": " + detail) if detail else ""))
    if not good:
        failures.append(what)


def get(url, body=None, signed=False):
    headers = {"Content-Type": "application/json"}
    if signed:
        headers["Authorization"] = "Basic " + LOGIN
    request = urllib.request.Request(
        url, headers=headers, data=None if body is None else json.dumps(body).encode()
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def grafana(path, body=None):
    return get(GRAFANA + path, body, signed=True)


def prometheus(path, **query):
    return get("%s%s?%s" % (PROMETHEUS, path, urllib.parse.urlencode(query, doseq=True)))["data"]


def substitute(text, values):
    built_in = {"__rate_interval": "1m", "__interval_ms": "30000", "__interval": "30s",
                "__range_s": "900", "__range": "15m"}
    for name, value in list(built_in.items()) + sorted(values.items(), key=lambda i: -len(i[0])):
        text = re.sub(r"\$\{%s(:\w+)?\}|\[\[%s\]\]|\$%s(?![A-Za-z0-9_])" % ((re.escape(name),) * 3),
                      lambda _: value, text)
    return text


def variables(dashboard):
    """The value each of a dashboard's variables would start with."""
    values = {}
    for v in dashboard.get("templating", {}).get("list", []):
        query = v.get("query")
        query = query.get("query", "") if isinstance(query, dict) else (query or "")
        if v.get("type") == "query":
            found = re.match(r"\s*label_values\(\s*(?:(.*),\s*)?([A-Za-z_]\w*)\s*\)\s*$", query, re.S)
            options = []
            if found:
                match = substitute(found.group(1), values) if found.group(1) else None
                extra = {"match[]": match} if match else {}
                options = prometheus("/api/v1/label/%s/values" % found.group(2), **extra)
            many = v.get("includeAll") or v.get("multi")
            values[v["name"]] = ".*" if many or not options else options[0]
        elif v.get("type") == "interval":
            values[v["name"]] = "1m"
        else:
            current = v.get("current", {}).get("value", "")
            values[v["name"]] = current if isinstance(current, str) else ".*"
    return values


def panels(items):
    for panel in items:
        yield panel
        yield from panels(panel.get("panels") or [])


def run_query(source, expr):
    query = {"refId": "A", "datasource": source, "expr": expr, "intervalMs": 30000,
             "maxDataPoints": 200, "range": True, "instant": False, "queryType": "range"}
    try:
        answer = grafana("/api/ds/query", {"queries": [query], "from": "now-15m", "to": "now"})
    except urllib.error.HTTPError as error:
        return "error: " + error.read().decode()[:200]
    result = answer["results"]["A"]
    if result.get("error"):
        return "error: " + result["error"][:200]
    full = any(any(len(column) for column in frame["data"]["values"]) for frame in result.get("frames", []))
    return "data" if full else "empty"


print("Prometheus targets")
targets = prometheus("/api/v1/targets", state="active")["activeTargets"]
for target in sorted(targets, key=lambda t: t["labels"]["job"]):
    labels = target["labels"]
    if target["health"] != "up":
        check(False, "%s %s" % (labels["job"], labels.get("instance")), target.get("lastError", ""))
check(bool(targets) and all(t["health"] == "up" for t in targets),
      "%d of %d targets up" % (sum(t["health"] == "up" for t in targets), len(targets)))
probes = prometheus("/api/v1/query", query="probe_success")["result"]
for probe in probes:
    check(probe["value"][1] == "1", "probe %s" % probe["metric"].get("service"))

print("Grafana")
try:
    get(GRAFANA + "/api/search")
    check(False, "a stranger is refused")
except urllib.error.HTTPError as error:
    check(error.code == 401, "a stranger is refused", "HTTP %d" % error.code)
for uid in ("prometheus", "loki", "jaeger"):
    try:
        health = grafana("/api/datasources/uid/%s/health" % uid)
        check(health.get("status") == "OK", "data source " + uid, health.get("message", "")[:80])
    except urllib.error.HTTPError as error:
        check(False, "data source " + uid, error.read().decode()[:160])

print("Dashboards")
found = grafana("/api/search?type=dash-db&limit=100")
check(len(found) >= 6, "%d dashboards loaded" % len(found))
for item in sorted(found, key=lambda i: i["title"]):
    dashboard = grafana("/api/dashboards/uid/" + item["uid"])["dashboard"]
    values = variables(dashboard)
    counts, empty = {"data": 0, "empty": 0, "error": 0}, []
    for panel in panels(dashboard.get("panels") or [r for row in dashboard.get("rows", []) for r in row["panels"]]):
        results = []
        for target in panel.get("targets") or []:
            if not target.get("expr") or target.get("hide"):
                continue
            source = panel.get("datasource") or {}
            source = source if isinstance(source, dict) else {}
            kind = "loki" if source.get("uid") == "loki" else "prometheus"
            results.append(run_query({"type": kind, "uid": kind}, substitute(target["expr"], values)))
        if not results:
            continue
        if any(r.startswith("error") for r in results):
            counts["error"] += 1
            empty.append("%s (%s)" % (panel.get("title"), next(r for r in results if r.startswith("error"))))
        elif "data" in results:
            counts["data"] += 1
        else:
            counts["empty"] += 1
            empty.append(panel.get("title") or "(untitled)")
    check(counts["data"] > 0 and not counts["error"], item["title"],
          "%(data)d panels with data, %(empty)d empty, %(error)d failing" % counts)
    for title in empty:
        print("         - " + title)

print("Alerts")
groups = grafana("/api/prometheus/grafana/api/v1/rules")["data"]["groups"]
rules = [r for g in groups for r in g["rules"]]
check(len(rules) == 7, "%d alert rules loaded" % len(rules))
for rule in rules:
    check(rule.get("health") in ("ok", "nodata"), "rule: " + rule["name"],
          "%s, %s %s" % (rule.get("state"), rule.get("health"), rule.get("lastError", "")[:120]))

print("Logs and traces")
try:
    services = grafana("/api/datasources/proxy/uid/loki/loki/api/v1/label/service/values").get("data") or []
    check("server" in services, "logs arrive", ", ".join(services))
    linked = run_query({"type": "loki", "uid": "loki"}, '{service="server"} |~ "trace_id=[0-9a-f]{32}"')
    # Only an answer that went wrong writes such a line: none is fine.
    check(not linked.startswith("error"), "log lines with a trace id can be searched", linked)
    traced = get(JAEGER + "/api/services").get("data") or []
    check("tracklet-server" in traced, "traces arrive", ", ".join(traced))
    found = grafana("/api/datasources/proxy/uid/jaeger/api/traces?service=tracklet-server&limit=1")
    check(bool(found.get("data")), "Grafana can search traces")
except urllib.error.HTTPError as error:
    check(False, "logs and traces", "%s: HTTP %d" % (error.url, error.code))

if failures:
    sys.exit("\n%d checks failed" % len(failures))
print("\neverything answered")
