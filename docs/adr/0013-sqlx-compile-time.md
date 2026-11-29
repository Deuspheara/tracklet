# ADR 0013: Compile-time checked SQL

Status: accepted. Supersedes point (2) of ADR 0006 (queries were runtime-checked).

## Decision

Every static query in `crates/sync_server` and `crates/server` (and the `seed` tool) uses the sqlx macros (`query!`, `query_scalar!`) with string literals. Column names, parameter and result types, and nullability are verified by Postgres at compile time, so schema drift or a typo is a build error rather than a runtime failure.

- 56 call sites were converted (`sync_server/src/pg.rs` 25, `server` 25, `seed` 6, including the SAVEPOINT and SET TRANSACTION statements). **No genuinely dynamic `sqlx::query(...)` call remains.**
- Multi-statement scripts use `sqlx::raw_sql(...)` (`RELEASE SAVEPOINT sp; SAVEPOINT sp` and the rollback variants in `PgTx`). `raw_sql` takes several statements and no parameters; the macros cannot express it, so these stay unchecked. They are fixed string literals with no interpolation.
- Rows are read as anonymous records instead of `Row::get("col")`; the server-side `StoredTx`, `Row` and `SyncAction` types are built from them explicitly.

## Overrides used

- `"col!"` on columns Postgres reports as nullable although they cannot be: joined columns (`e.id AS "id!"` in `by_index`, `find`, `get_many`, `me`) and `COALESCE(MAX(..), 0) AS "s!"`.
- `UNNEST($n::type[])` parameters carry the element type in the cast; `&[&str]` arguments are given `as &[&str]`, and the nullable `applied_txs.error` column is bound as `&[Option<String>]`.
- uuid, `uuid[]` (`Vec<Uuid>`) and `bytea` (`Vec<u8>`) map natively and no `as "x: Type"` overrides were needed because the schema uses only built-in Postgres types.

## Offline builds

`.sqlx/` holds the query metadata and is committed. With `SQLX_OFFLINE=true` the workspace builds and tests compile with no database.

- `just sqlx-prepare` regenerates it (needs the migrated dev database: `just migrate`). Run it whenever a query or a migration changes.
- `just sqlx-check` fails if it is stale. CI runs `cargo sqlx prepare --workspace --check` against a Postgres service container with migrations applied, then builds, lints and tests with `SQLX_OFFLINE=true`.
- The Dockerfile sets `SQLX_OFFLINE=true` in the builder stage; `.sqlx/` and `migrations/` arrive with `COPY . .` before `cargo build` (the cargo-chef dependency layer does not compile our crates, so it is unaffected).
- sqlx-cli is pinned to 0.9.1 to match the `sqlx` version in `Cargo.lock`.

## Consequences

Migrations and queries are changed together and `.sqlx/` is part of the diff. Integration tests (`sqlx::test`) still run against real Postgres; they now cover behavior rather than SQL validity.
