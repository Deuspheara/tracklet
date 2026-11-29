# ADR 0004: CRDT only for rich text (Loro); scalar fields are server-ordered LWW

**Status:** accepted

## Context
Most fields are small scalars where last-writer-wins per field in server order is what users expect; text needs real merging.

## Decision
Description and comment bodies are Loro documents stored as snapshots and synced as incremental update bytes (commutative, idempotent). Everything else is plain fields. Rebase on the client re-applies pending local ops over the server value, so the UI never flickers back.

## Alternatives considered
A CRDT for every field (more state, surprising semantics); OT (needs a central transform service).

## Consequences
Loro update bytes depend on causal dependencies: updates are applied in order per client and the simulation checks convergence. Snapshot bytes may differ between replicas for equal documents, so equality is by content.
