# Architecture

Tracklet is local-first: every read comes from an in-memory object pool, every write is applied optimistically in the same frame, and a sync engine converges all clients through one ordered log per workspace.

```mermaid
flowchart LR
  subgraph Client["Desktop (GPUI)"]
    UI[Views / actions] -->|reads| Pool[(Object pool + indexes)]
    UI -->|mutate| Core[ClientCore<br/>outbox · rebase · undo]
    Core --> Pool
    Core -->|PersistBatch| SQ[(SQLite thread<br/>WAL · FTS5 · outbox)]
    RT[Runtime<br/>WebSocket · bootstrap · loader] <--> Core
  end
  subgraph Server["Server replicas (axum)"]
    GW[WS gateway<br/>Session per socket] --> Eng[Engine<br/>mutation pipeline]
    Hub[Hub: 1 bus subscription / workspace] --> GW
    Eng -->|tx| PG[(Postgres<br/>entities · sync_actions)]
    Eng -->|after commit| NATS{{NATS}}
    NATS --> Hub
    API[Public API / MCP] --> Eng
    Snap[Snapshot + compaction job] --> S3[(S3-compatible storage)]
  end
  RT <-->|MessagePack+zstd frames| GW
  RT -->|GET /sync/snapshots (presigned)| S3
  Agent[AI agent] -->|MCP / REST| API
```

## Crates
| crate | role |
|---|---|
| `model` | entities, field metadata, sync-group rules, validation, compile-time `SCHEMA_HASH`, fractional keys, Loro helpers (pure) |
| `protocol` | wire messages, codec (MessagePack + zstd + dictionary), versioning (pure) |
| `bus` | `Bus` trait: in-memory, null, NATS |
| `sync_server` | `Store` traits (`MemStore`, `PgStore`), authz, mutation `Engine`, per-socket `Session`, catch-up, snapshots |
| `server` | axum binary: auth, WebSocket gateway, bootstrap/range/batch, public API, the web app's API (`web/`, ADR 0021), snapshots/compaction, metrics |
| `sync_client` | `ClientCore` (pool, queries, outbox, rebase, undo, gap repair), `BatchLoader`; `runtime` feature = IO |
| `store_sqlite` | `LocalStore` on a dedicated SQLite thread |
| `sim` | deterministic multi-client simulation |
| `ui` / `desktop` | component library + the GPUI app |
| `apps/web` (not a crate) | the browser app: React on `/api/web`, see `apps/web/README.md` |
| `apps/mobile` (not a crate) | the iOS and Android app: Kotlin Multiplatform on `/api/web` (ADR 0023), see `apps/mobile/README.md` |
| `tools` | what an agent can do (`ToolSpec`, `Tool`) and the gate that decides whether a call may happen (pure) |
| `connectors` | what Tracklet needs from an outside product (`ConnectorGateway`); the GitHub App called directly, and a stand-in GitHub |
| `worker` | the Temporal workflows and activities that sync connections, run beside the server |
| `mcp` | MCP tools over the public API: the stdio program, and the library behind the server's `/mcp` and `/mcp/readonly` (each call is made on the API with the caller's token) |
| `seed`, `bench` | demo data; latency/load/chaos drivers |

**Periodic jobs** (`server/src/jobs`: snapshots and compaction, pruning, automations, recurring issues, reminders, notification mails, pushes, outgoing webhooks) run on one replica each: the one holding the job's Postgres session lock, taken on a connection of its own. If that replica stops or loses the connection, another takes the job within about 15 s (a replica that dies without closing it hands over once Postgres notices). The lock is not a fence: a pass already running when it is lost still finishes. A transaction-mode connection pooler between server and Postgres would break it.

**Connections** (`server/src/integrations`, `crates/worker`; off without a GitHub App and Temporal). A signed delivery is stored with a row in `workflow_outbox` and answered; the dispatcher sends each row to the connection's workflow with signal-with-start, so Temporal being down only delays. The workflow runs two activities: apply the waiting deliveries, or compare the repositories with GitHub (every 2 to 12 hours when webhooks work, more often when they do not). Both write through the engine as the GitHub actor and are safe to run again. Core reading, writing and live sync never touch Temporal.

**Agents** (`server/src/ai`, `crates/tools`). Every call, from an API key (MCP) or from an agent run, goes the same way: the tool previews it (checking the rights of the person it acts for), the gate counts rows under a per-person lock and allows it, refuses it or asks for approval, execution writes through the engine with the shown rows as preconditions, and the call, its approval and its undo data are kept. A run is a Temporal workflow whose steps are a model turn (Claude Messages API, replies stored and replayed unchanged), each call, and the results sent back; its history holds only ids.

## Lifecycle of a mutation
```mermaid
sequenceDiagram
  participant U as UI
  participant C as ClientCore
  participant S as Session/Engine
  participant P as Postgres
  participant N as NATS
  participant O as Other clients
  U->>C: mutate(ops)  (same frame)
  C->>C: validate · inverse for undo · apply to pool · outbox (Pending)
  C->>S: Tx over WebSocket (pipelined, window 64)
  S->>P: BEGIN · lock workspace row · idempotency(tx_id)
  S->>P: validate · authz · write rows · history/notifications
  S->>P: append sync_actions (last+1…) · record tx_id · COMMIT
  S-->>C: Ack(sync_id)
  S->>N: publish Packet(from,to,actions)
  N-->>O: fan-out (filtered by sync group, 5 ms batching)
  N-->>C: own Delta
  C->>C: apply to confirmed base; re-apply pending ops on top; Confirmed ⇒ drop from outbox
  Note over C: Nack ⇒ remove tx, recompute affected rows (rollback + rebase), quiet toast
```
Local state per entity = confirmed base (shadow) + pending ops, recomputed by one function, so rebase, rollback, delete-wins and visibility changes share the same code path.

Delete wins, but undo loses no text: a deleted row that holds rich text is kept aside for 30 days (`deleted_rows`, never sent to clients). Text updates that arrive after the delete merge into that copy, under the same permissions, and an insert of the same row for the same audience merges it back (`sync_server/src/engine/restore.rs`). Deletions made before the server kept copies have none.

## Bootstrap, catch-up, gap repair
```mermaid
flowchart TD
  Start[App start] --> Local{Local DB with<br/>matching schema_hash?}
  Local -- yes --> Paint[Paint ui_snapshot] --> Hydrate[Hydrate pool + replay outbox] --> WS
  Local -- no --> Boot
  Boot[Bootstrap] -->|1. per-group snapshots in S3 (presigned, parallel)| Install
  Boot -->|2. fallback: GET /sync/bootstrap streaming frames + metadata check| Install
  Install[Install atomically; cursor = oldest snapshot; per-group floors] --> WS
  WS[WebSocket Hello{version, schema, last_sync_id}] --> R{Reject?}
  R -- NeedBootstrap (cursor too old, access changed, no history) --> Boot
  R -- ok --> Catch[Stream missed actions from sync_actions, filtered by groups] --> Live[Live push via hub]
  Live --> Hole{Packet.from > cursor<br/>or heartbeat Tip > cursor?}
  Hole -- yes --> Range[Range request / GET /sync/range] --> Live
```
Packets carry a sync-id range, so a client advances its cursor even when its groups were filtered out, and notices holes. The server also fills holes itself when it sees a gap in bus packets. `Tip` rides on the 15 s ping so a lost *last* packet is repaired too.

## Access
Groups (workspace, team, user, role) are derived from fields by model metadata. `authz` is the only permission module; the engine calls it for every write and every read path filters by group. Membership changes emit `Covering` actions (ADR 0007). Rows that break the cross-row rules (written before they were enforced) are found and fixed by `server --repair-integrity` (dry run by default; `sync_server/src/engine/repair.rs`, `docs/DEVELOPMENT.md`, "Maintenance").

## Issue activity
`IssueActivity` (one row per issue, id derived from the issue's) holds when the issue last changed and since when it has had its status. Only the engine writes it (`sync_server/src/engine/activity.rs`), clients index it by issue (`desktop/src/data/activity.rs`) for ordering, the "Time in status" filter and column, and the status hover (time in each status, from history). The server fills it for older issues once at start.

## GitHub integration
`server/src/github/`: GitHub posts to one webhook per workspace; nothing is read before the signature of the exact bytes checks out. A delivery is parsed into bounded values, matched to issues of the enabled teams only, planned on the rows in hand (`plan.rs`, pure) and written through the `Engine` as a system actor (`model::github_actor_id`, no account), so clients receive links, history and moves like any other change. Clients can never write a `GitLink`. Deliveries of one workspace are serialized (process mutex, then a Postgres advisory lock).

## Observability
`tracing` logs, Prometheus metrics at `/metrics` (`tracklet_mutation_seconds`, `tracklet_mutations_total`, `tracklet_ws_connections`, `tracklet_gap_repairs_total`), Grafana dashboards and, in production, the whole monitoring stack in `monitoring/` (docs/monitoring.md). The server exports traces over OTLP when `OTLP_ENDPOINT` is set (ADR 0016).

## What the phone apps keep

The copy of a workspace on a phone comes from the server and is left out of backups.

- **iOS:** the databases and what the share extension leaves are under complete file protection:
  they can be read only while the phone is unlocked. Nothing is opened before that. An app that
  works in the background while the phone is locked would have to revisit this.
- **Android:** the system's file encryption, in the storage opened by the first unlock. Nothing is
  put in the storage that is open before it.
- The apps do not encrypt the database themselves: a key the app can use at any time would add
  nothing to the system's protection.
