# ADR 0005: In-memory object pool + SQLite on one thread

**Status:** accepted

## Context
Reads must never wait for IO and a restart must be instant.

## Decision
The UI reads only from `Pool` (typed rows, secondary indexes, incremental live queries). SQLite (WAL, `synchronous=NORMAL`, FTS5) is owned by one thread fed by a channel; the core emits `PersistBatch`es (rows, cursor, groups, outbox changes) written in one transaction, so the cursor is persisted only with the rows it covers. A `ui_snapshot` row paints the last screen before the pool hydrates. A schema-hash or workspace mismatch wipes the file and re-bootstraps.

## Alternatives considered
Query SQLite from the UI (rejected: latency and threading); sled/redb (no FTS).

## Consequences
Memory use is proportional to the workspace (≈180 MB RSS for 10k issues plus lazy models).
