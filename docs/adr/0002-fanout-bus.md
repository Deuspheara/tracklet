# ADR 0002: NATS for fan-out, never Postgres LISTEN/NOTIFY

**Status:** accepted

## Context
After commit every gateway replica must learn about the change quickly.

## Decision
Publish the full packet on NATS subject `ws.<workspace>` after commit (best-effort). Each gateway keeps one subscription per workspace and fans out in memory to its sockets; sessions filter by sync group. Presence uses `presence.<workspace>` on NATS core. A `Bus` trait with in-memory, null and NATS implementations keeps tests and the simulation independent of NATS. Delivery is *not* guaranteed by the bus: gap repair (server-side hole fill, client `Range` requests, heartbeat `Tip`) is.

## Alternatives considered
Postgres LISTEN/NOTIFY: takes a global lock at commit and can stall the database under concurrent writes. JetStream durable consumers: unnecessary once gap repair exists (JetStream is enabled for later).

## Consequences
A lost NATS message costs one extra range read, never data. Two replicas behind Caddy were verified to fan out across instances.
