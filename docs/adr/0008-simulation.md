# ADR 0008: Deterministic simulation drives the real server and client cores

**Status:** accepted

## Context
Sync bugs hide in interleavings of delay, loss, reconnects, crashes and access changes.

## Decision
`crates/sim` runs 2–20 clients (`ClientCore`) against the real `Engine`/`Session` over `MemStore` with a seeded RNG and virtual time: message delay/reorder/duplication, connection resets, partitions with heartbeat detection, bus loss, crash + outbox replay, membership churn, guest/outsider rejections. After healing it asserts every pool equals the server state visible to its groups, the outbox is empty and cursors reached the tip. Same seed ⇒ same run (HashMap iteration and Loro peer ids are made deterministic). Network model: server→client reordering is only applied after the handshake (a WebSocket is ordered; handshake order is protocol-guaranteed).

## Alternatives considered
Jepsen-style testing against Docker (slow, not reproducible); proptest only (no whole-system interleavings).

## Consequences
Dozens of real bugs found. Runs: 1,000 seeds ≈ 10 s in release (CI); `--long` = 100,000 seeds.
