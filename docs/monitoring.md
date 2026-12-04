# Monitoring

Metrics of the host and its containers, logs, traces, dashboards and alerts for the production
stack, all configured by files. It is one more compose file, `deploy/compose.monitoring.yml`,
that `deploy/ctl.sh` adds when `MONITORING=1` is in `deploy/.env`.

**Why a file of its own and not profiles:** `ctl.sh` already builds the deployment out of overlay
files (`TUNNEL_PORT`, `WEB_DIR`, `TEMPORAL`). Monitoring joins the same compose project, so it can
reach the private network; switching the setting off removes it without touching Tracklet's own
definitions.

Errors of the server, the browser app and the apps also go to Sentry when a DSN is set:
[Sentry](sentry.md).

## What runs

| Service | What it does | Memory limit | Keeps |
|---|---|---|---|
| prometheus | scrapes every 15 s | 512 MB | 30 days, at most 5 GB |
| node-exporter | the host: CPU, memory, disks, network | 64 MB | |
| cadvisor | each container (all projects on the host) | 512 MB | |
| postgres-exporter | Postgres, as the role `tracklet_monitor` | 64 MB | |
| nats-exporter | NATS (its own port 8222 answers JSON, which Prometheus cannot read) | 32 MB | |
| blackbox | probes the services without metrics, and the public address | 64 MB | |
| loki | stores logs | 384 MB | 14 days |
| alloy | ships container logs to Loki | 256 MB | |
| socket-proxy | read-only door to Docker for alloy and dozzle | 32 MB | |
| otel-collector | takes traces, and the object store's metrics | 192 MB | |
| jaeger | stores and shows traces | 384 MB | 3 days |
| grafana | dashboards and alerts | 768 MB | |
| dozzle | live container logs | 128 MB | |

Jaeger is held at 2.20: later versions removed the query API that Grafana's data source uses.

The object store (RustFS) has no endpoint to scrape: it pushes its metrics to the collector, which
Prometheus reads. The worker and the backup service have no network endpoint: they are watched by
whether their container is there. Temporal's own metrics are not collected.

## Starting it

1. In `deploy/.env` on the server:
   ```
   MONITORING=1
   GRAFANA_DOMAIN=grafana.example.com
   ALERT_EMAIL=you@example.com
   ```
   `TEMPORAL=1` and the `SMTP_` settings must be there already. `ctl.sh` makes
   `GRAFANA_ADMIN_PASSWORD`, `MONITORING_DB_PASSWORD`, `GRAFANA_SMTP_FROM` and `DOCKER_GID` if
   they are empty. Every setting is described in `deploy/env.example`.
2. Point the address at the server. Behind a tunnel (`TUNNEL_PORT`), add a public hostname for
   `GRAFANA_DOMAIN` to `http://localhost:<TUNNEL_PORT>`, the same target as Tracklet's, and put
   an access rule in front of it (Cloudflare Access). Without a tunnel, a DNS record: Caddy gets
   the certificate.
3. If the host's firewall drops traffic from containers to the host (UFW does), allow Prometheus
   to read node-exporter. The address exists only on this machine:
   ```
   sudo ufw allow from 172.30.97.0/24 to 172.30.97.1 port 9100 proto tcp comment 'monitoring: node-exporter'
   ```
4. `./ctl.sh upgrade`. Tracklet is started and checked first; if monitoring does not become
   healthy, `ctl.sh` says so and Tracklet keeps running.
5. `python3 -I ~/tracklet/monitoring/check.py` on the server: every target, dashboard and alert
   rule, logs and traces.

Nothing here changes existing data. It adds one Postgres role (`monitoring/postgres/role.sh`, run
at each start) and its own volumes.

**Turning it off:** remove `MONITORING=1` and run `./ctl.sh up`. The volumes stay.

## Addresses

| What | Address | Sign-in |
|---|---|---|
| Grafana | `https://<GRAFANA_DOMAIN>` | access rule, then `GRAFANA_ADMIN_USER` / `GRAFANA_ADMIN_PASSWORD` |
| Grafana, through SSH | `http://localhost:3300` | see below |
| Prometheus | `http://localhost:9090` | none: this machine only |
| Jaeger | `http://localhost:16686` | none: this machine only |
| Dozzle | `http://localhost:8301` | none: this machine only |

The last four listen on the server's `127.0.0.1` only. From your computer:

```
ssh -L 3300:localhost:3300 -L 9090:localhost:9090 -L 16686:localhost:16686 -L 8301:localhost:8301 vps
```

(`vps` stands for your server, with its port and key.) Grafana's cookie is marked secure: Chrome
and Firefox accept it on `http://localhost`, Safari does not.

The password in `.env` is used when Grafana's volume is new. To change it later:
`./ctl.sh compose exec grafana grafana cli admin reset-admin-password <new password>`.

## Dashboards

In the folder **Tracklet**; the home page is **Tracklet Overview**. The others are community
dashboards (Node Exporter Full, cAdvisor, PostgreSQL, NATS) and Tracklet's sync latency. Some of
their panels stay empty: they show features this stack does not have. `check.py` lists them.

**Logs and traces:** a line the server writes while answering a request carries `trace_id=…`.
At the default log level most requests write no such line; one that failed with a server error does.
`RUST_LOG=tower_http=debug` would add a line for each; the server's compose files do not pass that
setting today. In Grafana's Explore, **Open trace** on such a line shows the trace; a span's **Logs**
button shows the lines of its trace. Requests for `/healthz` and `/metrics` are not traced. A
trace holds the route's pattern, never the path or the content.

**Add or change a dashboard:** put its JSON in `monitoring/grafana/dashboards/` with the data
source uid `prometheus`, `loki` or `jaeger` and a uid of its own, then deploy. Changes made in
Grafana are not saved. The overview and the community ones are written by
`monitoring/grafana/dashboards.py` (`--fetch` downloads the pinned community revisions again).

## Lines in "Recent errors" that need nothing

The panel shows every line Loki reads as an error, over the dashboard's time range. These come
from starting or checking things, once each, and are left visible:

| Line | When |
|---|---|
| loki `error getting ingester clients ... empty ring` | Loki starting |
| alloy `could not fetch logs for container ... dead or marked for removal` | a container being replaced |
| cadvisor `Error while processing event ... no such file or directory` (a warning: the panel no longer shows it) | a sign-in session of the host ending |
| temporal `Queue reader unable to retrieve tasks ... shard status unknown` | Temporal starting |
| postgres `relation "schema_version" does not exist` | Temporal's databases being made, the first time |
| postgres `permission denied for database "tracklet"` | a check that Temporal's role cannot read Tracklet's data. Not expected otherwise |
| grafana `Missing notification reason` | a test sent to a contact point |

## Alerts

`monitoring/grafana/provisioning/alerting/`: CPU above 85% for 10 minutes, memory above 90% for
5, disk above 85%, a target or probe down for 2, the worker or backup container missing, a
container restarted more than twice in 15 minutes (counted from its start times), Postgres above
80% of its connections. They are mailed to `ALERT_EMAIL` through the `SMTP_` settings. Discord and
Telegram are commented examples in `contact-points.yml`.

If the whole server is down, nothing here can say so: that needs a check from outside.

## Adding a scrape target

Put the service on the `telemetry` network (in `compose.monitoring.yml`), add a job to
`monitoring/prometheus/prometheus.yml`, deploy. To only check that something answers, add it to
the `probe` job with `service` and `module` labels.

## Exposure

Nothing is published to the internet by the stack: behind a tunnel, Caddy listens on
`127.0.0.1:<TUNNEL_PORT>`; Grafana, Prometheus, Jaeger and Dozzle on `127.0.0.1`. Postgres, NATS,
the object store, Temporal, Loki, the collector and every exporter publish no port. No port was
public before this either, so none had to be removed. The development stack
(`docker-compose.yml`) publishes on `127.0.0.1` only, has no anonymous Grafana any more, and keeps
`mailpit` and `toxiproxy` in the `dev` profile (`just up` names them, which starts them).

What to know:

- **cAdvisor is privileged** and sees the whole host. It has no port and no route out.
- **The Docker socket** gives control of the host to whoever can use it, even mounted read-only.
  Alloy and Dozzle reach it only through the proxy, which allows listing containers, their
  details, logs and figures. Details include environment variables, so those two can read every
  container's secrets; neither has a public address.
- **Logs** are kept for this compose project only; `LOG_PROJECTS` widens that. Figures cover all
  containers of the host.
- **node-exporter** is on the host's network, listening on the monitoring network's gateway.

## Error reports

Separate from this stack: with `SENTRY_DSN` set, the server and worker send their `error!` lines
and panics to Sentry (project `tracklet-server` for ours), filtered and throttled
([ADR 0033](adr/0033-server-error-reports.md); `deploy/README.md`, "Error reports"). The log lines
stay here as well.

## Trying changes

```
python3 -I deploy/test/drill.py --monitoring
```

from a copy of the code without `.git` (`git archive HEAD | tar -x -C <dir>`). It runs the whole
deployment with a mail catcher, checks it with `check.py`, waits for a real alert mail, and removes
everything. On Docker Desktop the host figures are the virtual machine's.
