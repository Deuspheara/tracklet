# ADR 0001: One monotonic sync_id per workspace, row-lock ordered

**Status:** accepted

## Context
Clients need a total order of changes to resume from a cursor. A global BIGSERIAL hands out ids before commit, so a tailer can observe N+1 committed before N and skip rows.

## Decision
Every mutation takes the per-workspace row in `workspace_sync_state` (`INSERT … ON CONFLICT DO UPDATE … RETURNING`, one statement) at the start of its transaction and holds it until commit. Ids are `last+1…last+n`, so commit order equals id order and ids never skip. A final `UPDATE … WHERE last_sync_id = <locked value>` asserts nothing moved under the lock. Writes are serialized per workspace only; workspaces scale independently and can be sharded by `workspace_id`.

## Alternatives considered
Global sequence (rejected: gaps/reordering); allocating ids last, as in the brief's step order (rejected: the pipeline reads rows before the lock, so concurrent writers would lose field updates in read-modify-write; we lock first and allocate at the end of the same transaction, which has the same visible semantics); advisory locks (equivalent, less discoverable).

## Consequences
Per-workspace write throughput is bounded by transaction time (measured p50 5.6 ms, p99 11 ms ⇒ ~170 tx/s/workspace). A burst of 500 offline edits from two clients takes ~3–4 s to drain; group commit is the planned fix (see STATUS).
