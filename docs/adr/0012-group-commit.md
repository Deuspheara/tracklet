# ADR 0012: Server group commit

Status: accepted. Supersedes the "one Postgres transaction per client transaction" part of ADR 0001; the ordering guarantees of ADR 0001 are unchanged.

## Problem
Each client `Transaction` ran its own Postgres transaction (begin, workspace row lock, ~12 statements, commit), so a workspace was limited to ~170 tx/s. Draining 500 offline edits on reconnect took ~1.8 s of server time. The WebSocket loop also awaited each reply before reading the next frame, so even a pipelining client (window 64) reached the engine one transaction at a time.

## Design
- **Queue and leader (engine).** `Engine::submit(ctx, tx) -> Pending` enqueues synchronously (submission order is application order) on a per-workspace queue. The submitter that finds no leader spawns one (`tokio::spawn`); the leader drains up to `MAX_BATCH = 64` queued transactions, applies them, then loops until the queue is empty and exits. A lone edit is served immediately: no timer, no wait for company. Without a Tokio runtime (the deterministic simulation) the awaiting caller leads inline. `Engine::mutate` is `submit(..).wait()`, so all callers (HTTP API, seed, tests) are unchanged. `Engine` is `Clone` (shared queue map); `max_batch` can be lowered for A/B benchmarks.
- **One storage transaction per batch.** `begin`, `lock` once, then per transaction: idempotency check (stored result, including one recorded earlier in the same batch), principal from memberships, `SAVEPOINT`, apply ops, then either `append` + release (accepted) or `ROLLBACK TO SAVEPOINT` + `record_tx` of the rejection (authz, validation, any `Reject`). `sync_id`s are assigned from a running cursor, so they are contiguous and follow submission order; a rejected transaction consumes no ids and no issue numbers (counters live in the savepoint). Authorization is evaluated per transaction exactly as before. A real storage error aborts the batch; the members are then retried individually so one poisonous transaction cannot fail its neighbours.
- **Store API.** `StoreTx` gains `savepoint`, `rollback_savepoint`, `release_savepoint` (nestable, innermost) and an optional `prefetch_tx_results`. `record_tx` is not undone by a savepoint rollback (call it after). `append` may be called repeatedly and must continue from the last id. `MemStore` implements the same semantics (snapshot overlay per savepoint; `tx_result` sees in-transaction records), so the simulation exercises the same engine path.
- **One packet per batch.** After commit one `Packet { from_sync_id: last, to_sync_id: cursor, actions }` is published. Clients and sessions already treat packets as ranges and filter per action (gap detection compares `from_sync_id` with the cursor; acks are matched by `tx_id`), so the wire format is unchanged and old clients work. Rejected transactions contribute no actions. Publishing remains best-effort with gap repair.
- **Gateway read-ahead.** `Session::submit_tx` enqueues immediately and returns the reply future. The WebSocket loop pushes these into a `FuturesOrdered` (replies in order, flushed as soon as ready) and, after a `Tx`, also takes frames that are already buffered (`now_or_never`, never waiting), so a pipelined burst forms one batch.
- **Fewer round trips inside `PgTx`.** Per-statement latency (~0.25 ms through Docker) dominated, not fsync, so batching alone gained little (1.8 s to 1.4 s for 500 tx). `PgTx` is now a write-through cache: rows and index lookups read once stay valid because the workspace lock excludes other writers (invalidated on `put`/`remove` of the same model, cleared on savepoint rollback); `tx_result`s for the whole batch are fetched in one query; `RELEASE`/`SAVEPOINT` (and rollback+release) share one simple-protocol statement; `sync_actions` rows and the counter bump are written in one `INSERT ... SELECT FROM UNNEST` + `UPDATE` at commit, `applied_txs` in one more. A transaction that inserts an issue now costs about 3 statements instead of 12.
- **Observability.** Span `sync.batch` (workspace, size, from_sync_id, to_sync_id) contains one `sync.mutate` span per transaction (tx_id, sync_id). Histogram `tracklet_batch_size`; `tracklet_mutation_seconds` is now measured from enqueue, so it includes queue wait (it is what a client experiences).

## Tests
Shared scenarios run on MemStore and Postgres: rejection in the middle of a batch (invalid op, authz denial), duplicate tx in the batch, replay of accepted and rejected txs afterwards, contiguous ids in submission order, dense issue numbers, same-row updates around a rejected one (no leaked writes), exactly one packet per batch. A Postgres test runs 20 concurrent writers each pipelining bursts (with rejections and duplicates) while a reader asserts no gap and monotonic ids. Simulation: 1,000 seeds hold all invariants (it uses the inline leader, batches of one; batching semantics are covered by the shared scenarios because the simulation and the tests share MemStore).

## Numbers (Apple silicon, Docker Postgres; the host was shared and heavily loaded, load average 10-35, so tails are noisy; A/B runs interleaved)
| | before | after |
|---|---|---|
| 500 pipelined tx, one workspace (`drain_throughput`, release) | 1.83 s | 0.57 s (max_batch 8: 0.87 s; max_batch 1 with the new store path: 1.4-1.6 s) |
| Offline 500 edits on 2 clients, converged after reconnect (chaos outage, 4 interleaved runs each) | 1.56, 2.10, 2.66 s (one 17 s outlier) | 0.83, 0.89, 0.90, 1.05 s |
| Single-edit server mutation p50 (load bench, 50 ws, 200 writes/s) | 4.2-5.3 ms | 4.1-5.1 ms |
| Latency bench p95 (300 edits, budget < 50 ms) | 24-26 ms (quiet runs) | 23-25 ms (quiet runs) |
| Load bench p99 (budget < 25 ms) | 50-480 ms under load, best 22 ms | 33-160 ms under load, best 31 ms |

The offline convergence now includes ~0.5 s of client reconnect backoff, so the server part is a minor share. The load p99 budget could not be demonstrated while other processes saturated the machine; p50 and the single-edit path are unchanged (writers are spread over 50 workspaces, so batch size stays 1 there, as intended), and the tails are the same order as the baseline measured in the same conditions.

## Consequences and limits
- Throughput per workspace rises with queue depth; with depth 1 behaviour equals the old path plus one savepoint round trip, offset by fewer statements.
- A batch holds the workspace lock for its whole duration (about 1 ms per tx), bounded by `MAX_BATCH`. Latency for a transaction arriving during a batch is at most one batch.
- The leader task is spawned, so a dropped caller cannot strand queued jobs.
- Deferred appends mean `sync_actions` and `applied_txs` rows appear only at commit; nothing outside the transaction could see them before anyway.
