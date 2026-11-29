# ADR 0006: Deviations forced by the environment

**Status:** accepted

## Context
Some choices in the brief could not be followed literally here.

## Decision
(1) MinIO images are not pullable from the registries reachable from this environment (`unauthorized` on Docker Hub and quay.io), so the dev stack runs RustFS, an S3-compatible store; the service keeps the name `minio` and everything is configured through `S3_*` variables, so MinIO drops in unchanged. (2) sqlx compile-time macros need a database or committed `.sqlx` metadata at build time; queries were runtime-checked and covered by `sqlx::test` integration tests against real Postgres (superseded by ADR 0013: compile-time checked with committed `.sqlx` data). (3) Entities live in one generic `entities` table (MessagePack fields + group array) with an `entity_refs` index table instead of 15 typed tables: one schema serves every model, the mutation pipeline stays generic, and the client mirrors it. (4) The GPUI companion crate is `gpui-pre-platform` (the brief calls it `gpui_platform`); GPUI 0.3.14 requires Rust ≥ 1.96 (`Option::map_or_default`), so the toolchain was upgraded to 1.100.

## Alternatives considered
Per-model tables (more migrations, no behavioural gain); staying on MinIO by building it from source (out of scope).

## Consequences
Per-model SQL reporting needs JSON/MessagePack decoding; acceptable for an app whose reads happen on the client.
