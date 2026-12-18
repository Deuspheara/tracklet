# ADR 0005: In-memory object pool + SQLite on one thread

**Status:** accepted

## Context
Reads must never wait for IO and a restart must be instant.

## Decision
The UI reads only from `Pool` (typed rows, secondary indexes, incremental live queries). SQLite (WAL, `synchronous=NORMAL`, FTS5) is owned by one thread fed by a channel; the core emits `PersistBatch`es (rows, cursor, groups, outbox changes) written in one transaction, so the cursor is persisted only with the rows it covers. A `ui_snapshot` row paints the last screen before the pool hydrates. A schema-hash or workspace mismatch forgets the synced rows and re-bootstraps.

## Unsent changes
The outbox is the one thing the server cannot send again, so opening the database never deletes it.

- **Another schema:** synced rows, cursor and indexes are dropped; the outbox stays. `load` returns it with cursor 0, so the app bootstraps, replays it over the new rows and sends it. A change the server no longer accepts is rolled back and reported like any other rejection.
- **Another workspace in the same file:** its changes move to `outbox_held` under their workspace id and are never loaded or sent for another one. They go back to the outbox when that workspace opens the file.
- **A change this build cannot decode:** it moves to `outbox_held` with no workspace, byte for byte, together with every change made after it, which may build on it (the server drops an update to a missing row as if it had won). Earlier changes are replayed. Held ones are not put back automatically, because they would replay after newer changes.

Whatever is held is counted in `LoadedState::held`: the person is told at each start, online or not, and signing out keeps the file. A build older than this rule still wipes the outbox of a database written by a newer one. The browser store (`store_web`) does not follow this rule yet.

## Alternatives considered
Query SQLite from the UI (rejected: latency and threading); sled/redb (no FTS).

## Consequences
Memory use is proportional to the workspace (≈180 MB RSS for 10k issues plus lazy models).
