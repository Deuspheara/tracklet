#!/usr/bin/env python3
"""Writes the dashboards in monitoring/grafana/dashboards.

    python3 -I monitoring/grafana/dashboards.py            the Tracklet Overview
    python3 -I monitoring/grafana/dashboards.py --fetch    also download the community ones

The community dashboards come from grafana.com at the revisions below and are changed only so
that they use the provisioned data source and match this stack. Both outputs are committed;
Grafana reads the files, never grafana.com.
"""
import json
import os
import re
import sys
import urllib.request

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "dashboards")
PROM = {"type": "prometheus", "uid": "prometheus"}
LOKI = {"type": "loki", "uid": "loki"}

# file: (grafana.com id, revision, our uid, title)
COMMUNITY = {
    "node-exporter.json": (1860, 46, "node-exporter", "Host (Node Exporter Full)"),
    "containers.json": (19792, 6, "containers", "Containers (cAdvisor)"),
    "postgres.json": (9628, 8, "postgres", "PostgreSQL"),
    "nats.json": (2279, 1, "nats", "NATS"),
}


def save(name, dashboard):
    with open(os.path.join(HERE, name), "w") as out:
        json.dump(dashboard, out, indent=1, ensure_ascii=False)
        out.write("\n")
    print("wrote", name)


# -- community ---------------------------------------------------------------------------------
def point_at_prometheus(value, inputs):
    """Every reference to "the Prometheus of whoever imports this" becomes ours."""
    if isinstance(value, dict):
        if value.get("type") == "prometheus" and "uid" in value:
            return dict(PROM)
        return {
            k: (dict(PROM) if k == "datasource" and isinstance(v, str) and v.startswith("$") else
                point_at_prometheus(v, inputs))
            for k, v in value.items()
        }
    if isinstance(value, list):
        return [point_at_prometheus(v, inputs) for v in value]
    if isinstance(value, str):
        for name in inputs:
            if value in ("${%s}" % name, "$%s" % name):
                return dict(PROM)
    return value


def postgres_without_kubernetes(d):
    """9628 filters by Kubernetes namespace and release, which this stack does not have."""
    variables = d["templating"]["list"]
    d["templating"]["list"] = [v for v in variables if v["name"] not in ("namespace", "release")]
    for v in d["templating"]["list"]:
        if v["name"] == "instance":
            v["query"] = v["definition"] = "label_values(pg_up, instance)"
            v.pop("regex", None)
        if v["name"] in ("instance", "datname", "mode"):
            v["current"] = {}
    text = json.dumps(d)
    text = re.sub(r'(kubernetes_namespace|release)=\\"\$(namespace|release)\\",?\s*', "", text)
    return json.loads(text)


def fetch():
    for name, (number, revision, uid, title) in COMMUNITY.items():
        url = "https://grafana.com/api/dashboards/%d/revisions/%d/download" % (number, revision)
        request = urllib.request.Request(url, headers={"User-Agent": "dashboard-fetch"})
        with urllib.request.urlopen(request, timeout=60) as response:
            d = json.load(response)
        inputs = [i["name"] for i in d.pop("__inputs", [])]
        d.pop("__requires", None)
        d.pop("__elements", None)
        variables = d.get("templating", {}).get("list", [])
        inputs += [v["name"] for v in variables if v.get("type") == "datasource"]
        d.setdefault("templating", {})["list"] = [
            v for v in variables if v.get("type") != "datasource"
        ]
        d = point_at_prometheus(d, inputs)
        if number == 9628:
            d = postgres_checkpointer(postgres_without_kubernetes(d))
        if number == 19792:
            d = containers_without_unmeasured(d)
        d.update(id=None, uid=uid, title=title, tags=["tracklet"])
        d["description"] = "grafana.com dashboard %d, revision %d" % (number, revision)
        save(name, d)


def containers_without_unmeasured(d):
    """Panels of figures cAdvisor is told not to collect (compose.monitoring.yml)."""
    unmeasured = ("container_tasks_state", "container_cpu_load_average_10s")

    def keep(items):
        kept = []
        for p in items:
            if p.get("panels"):
                p["panels"] = keep(p["panels"])
            exprs = [t.get("expr", "") for t in p.get("targets") or []]
            if not (exprs and all(any(m in e for m in unmeasured) for e in exprs)):
                kept.append(p)
        return kept

    d["panels"] = keep(d["panels"])
    return d


def postgres_checkpointer(d):
    """Postgres 17 moved the checkpoint figures from pg_stat_bgwriter to pg_stat_checkpointer."""
    text = json.dumps(d)
    for part in ("write", "sync"):
        text = text.replace("pg_stat_bgwriter_checkpoint_%s_time_total" % part,
                            "pg_stat_checkpointer_%s_time_total" % part)
    return json.loads(text)


# -- Tracklet Overview -------------------------------------------------------------------------
class Page:
    def __init__(self):
        self.panels, self.x, self.y, self.tallest = [], 0, 0, 0

    def add(self, w, h, panel):
        if self.x + w > 24:
            self.x, self.y, self.tallest = 0, self.y + self.tallest, 0
        panel.update(id=len(self.panels) + 1, gridPos={"x": self.x, "y": self.y, "w": w, "h": h})
        self.panels.append(panel)
        self.x += w
        self.tallest = max(self.tallest, h)


def queries(source, items, instant=False):
    return [
        {"refId": chr(65 + i), "datasource": source, "expr": expr, "legendFormat": legend,
         "instant": instant, "range": not instant}
        for i, (expr, legend) in enumerate(items)
    ]


def stat(title, expr, unit, warn=None, bad=None):
    steps = [{"color": "green", "value": None}]
    if warn is not None:
        steps.append({"color": "orange", "value": warn})
    if bad is not None:
        steps.append({"color": "red", "value": bad})
    return {
        "type": "stat", "title": title, "datasource": PROM,
        "targets": queries(PROM, [(expr, title)]),
        "fieldConfig": {"defaults": {"unit": unit, "decimals": 0 if unit != "Bps" else 1,
                                     "thresholds": {"mode": "absolute", "steps": steps}},
                        "overrides": []},
        "options": {"reduceOptions": {"calcs": ["lastNotNull"]}, "colorMode": "value",
                    "graphMode": "area"},
    }


def graph(title, items, unit, maximum=None, stack=False):
    defaults = {"unit": unit, "min": 0, "custom": {"fillOpacity": 12, "lineWidth": 1,
                                                    "showPoints": "never"}}
    if maximum:
        defaults["max"] = maximum
    if stack:
        defaults["custom"]["stacking"] = {"mode": "normal"}
    return {
        "type": "timeseries", "title": title, "datasource": PROM,
        "targets": queries(PROM, items),
        "fieldConfig": {"defaults": defaults, "overrides": []},
        "options": {"legend": {"displayMode": "list", "placement": "bottom"},
                    "tooltip": {"mode": "multi", "sort": "desc"}},
    }


CPU = '100 * (1 - avg(rate(node_cpu_seconds_total{mode="idle"}[$__rate_interval])))'
RAM = "100 * (1 - sum(node_memory_MemAvailable_bytes) / sum(node_memory_MemTotal_bytes))"
# The fullest of the disks' file systems.
DISKS = 'fstype=~"ext[234]|xfs|btrfs|zfs"'
DISK = ("100 * max(1 - node_filesystem_avail_bytes{%s} / node_filesystem_size_bytes{%s})"
        % (DISKS, DISKS))
NIC = 'device!~"lo|veth.*|br-.*|docker.*|tailscale.*"'
RX = "sum(rate(node_network_receive_bytes_total{%s}[$__rate_interval]))" % NIC
TX = "sum(rate(node_network_transmit_bytes_total{%s}[$__rate_interval]))" % NIC
SERVICE = "container_label_com_docker_compose_service"


def overview():
    p = Page()
    p.add(4, 4, stat("CPU", CPU, "percent", 70, 85))
    p.add(4, 4, stat("Memory", RAM, "percent", 75, 90))
    p.add(4, 4, stat("Disk (fullest)", DISK, "percent", 70, 85))
    p.add(4, 4, stat("Network in", RX, "Bps"))
    p.add(4, 4, stat("Network out", TX, "Bps"))
    p.add(4, 4, stat("Targets down",
                     "count((up == 0) or (probe_success == 0)) or vector(0)", "none", 1, 1))
    p.add(6, 7, graph("CPU", [(CPU, "used")], "percent", 100))
    p.add(6, 7, graph("Memory", [(RAM, "used")], "percent", 100))
    p.add(6, 7, graph("Disk (fullest)", [(DISK, "used")], "percent", 100))
    p.add(6, 7, graph("Network", [(RX, "in"), (TX, "out")], "Bps"))

    up = [
        ("max by (service) (probe_success)", "{{service}}"),
        ('max by (job) (up{job=~"postgres|nats|loki|alloy|grafana|jaeger|otel-collector|node|cadvisor|prometheus"})',
         "{{job}}"),
        ('(time() - max by (%s) (container_last_seen{%s=~"worker|backup"})) < bool 90'
         % (SERVICE, SERVICE), "{{%s}}" % SERVICE),
    ]
    p.add(24, 6, {
        "type": "stat", "title": "Services", "datasource": PROM,
        "description": "Probed or scraped; the worker and backup: their container is there.",
        "targets": queries(PROM, up, instant=True),
        "fieldConfig": {"defaults": {
            "mappings": [{"type": "value", "options": {
                "0": {"text": "DOWN", "color": "red"}, "1": {"text": "UP", "color": "green"}}}],
            "thresholds": {"mode": "absolute", "steps": [{"color": "red", "value": None},
                                                          {"color": "green", "value": 1}]},
        }, "overrides": []},
        "options": {"reduceOptions": {"calcs": ["lastNotNull"]}, "colorMode": "background",
                    "textMode": "value_and_name", "graphMode": "none", "justifyMode": "center",
                    "text": {"titleSize": 13, "valueSize": 18}},
    })

    p.add(12, 8, graph("Top containers: CPU (cores)", [(
        'topk(8, sum by (name) (rate(container_cpu_usage_seconds_total{name!=""}[$__rate_interval])))',
        "{{name}}")], "none"))
    p.add(12, 8, graph("Top containers: memory", [(
        'topk(8, sum by (name) (container_memory_working_set_bytes{name!=""}))', "{{name}}")],
        "bytes"))

    p.add(8, 8, {
        "type": "bargauge", "title": "Container restarts (selected time)", "datasource": PROM,
        "targets": queries(PROM, [(
            'sort_desc(topk(8, changes(container_start_time_seconds{name!=""}[$__range])))',
            "{{name}}")], instant=True),
        "fieldConfig": {"defaults": {"decimals": 0, "min": 0, "thresholds": {
            "mode": "absolute", "steps": [{"color": "green", "value": None},
                                          {"color": "orange", "value": 1},
                                          {"color": "red", "value": 3}]}}, "overrides": []},
        "options": {"orientation": "horizontal", "displayMode": "basic",
                    "reduceOptions": {"calcs": ["lastNotNull"]}},
    })
    p.add(8, 8, graph("Postgres connections", [
        ("sum by (datname) (pg_stat_activity_count{datname!=\"\"})", "{{datname}}"),
        ("max(pg_settings_max_connections)", "limit")], "none"))
    p.add(8, 8, graph("NATS messages per second", [
        ("sum(rate(gnatsd_varz_in_msgs[$__rate_interval]))", "in"),
        ("sum(rate(gnatsd_varz_out_msgs[$__rate_interval]))", "out")], "none"))

    p.add(6, 7, graph("Tracklet: requests per second", [(
        "sum by (status) (rate(tracklet_http_requests_total[$__rate_interval]))", "{{status}}")],
        "reqps", stack=True))
    p.add(6, 7, graph("Tracklet: slowest routes (p99)", [(
        'topk(5, max by (route) (tracklet_http_request_seconds{quantile="0.99", route!~"/sync/ws.*"}))',
        "{{route}}")], "s"))
    p.add(6, 7, graph("Tracklet: edit latency", [
        ('max(tracklet_mutation_seconds{quantile="0.5"})', "p50"),
        ('max(tracklet_mutation_seconds{quantile="0.99"})', "p99")], "s"))
    p.add(6, 7, graph("Tracklet: connected apps", [("sum(tracklet_ws_connections)", "sockets")],
                      "none"))

    logs = '{project=~".+"} | detected_level=~"error|fatal|critical"'
    p.add(24, 10, {
        "type": "logs", "title": "Recent errors", "datasource": LOKI,
        "targets": queries(LOKI, [(logs, "")]),
        "options": {"showTime": True, "wrapLogMessage": True, "enableLogDetails": True,
                    "sortOrder": "Descending", "dedupStrategy": "none"},
    })

    save("tracklet-overview.json", {
        "uid": "tracklet-overview", "title": "Tracklet Overview", "tags": ["tracklet"],
        "schemaVersion": 41, "editable": False, "refresh": "30s",
        "time": {"from": "now-6h", "to": "now"}, "panels": p.panels,
    })


if __name__ == "__main__":
    if "--fetch" in sys.argv[1:]:
        fetch()
    overview()
