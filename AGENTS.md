# Quick start for AI agents (Tracklet)

If `AGENTS.local.md` exists beside this file, read it first: it holds the rules of this checkout
(work tracking, deployments, local data). It is not committed.

1. Read `docs/CODE_MAP.md` (what lives where) and `docs/CODE_STRUCTURE.md` (rules, naming). Do not read whole crates.
2. Change one screen: open `crates/desktop/src/screens/<screen>/mod.rs` header, then only the file you need. State: `state.rs`; mutations: `actions.rs`; pieces of UI: `parts/`.
3. Change a widget: `crates/ui/src/components/<name>.rs` (props + states documented at the top).
4. Look at it: `just capture <route> <theme> [--state ...]` (offscreen, never steals focus) and open `target/captures/*.png`.
5. Checks before commit: `just lint`, `cargo test --workspace` (Postgres/NATS/MinIO via `just up`); `scripts/test_parallel.py --workspace` runs the same tests faster. The browser build must still type-check: `scripts/web_build.sh check` (docs/CODE_STRUCTURE.md, "The browser build"). `SQLX_OFFLINE=true` is set in `.cargo/config.toml`; run `just sqlx-prepare` after changing SQL.
6. Disk: `target/` grows large. Check `df -h .` before large builds; keep to `target/` and at most one extra `CARGO_TARGET_DIR=target/agents` (remove it when done); never delete `target/release` while someone may run it.
7. Browser app: `apps/web` (read its `README.md` first), API in `crates/server/src/web`; check with `bun run check` and `bun run e2e` there.
8. Mobile app: `apps/mobile` (Kotlin Multiplatform, read its `README.md` first; files are listed in `docs/CODE_MAP.md`). Screen logic: `feature/<name>` (`commonMain`); interfaces: SwiftUI in `iosApp`, Jetpack Compose in each module's `androidMain` and `core/designsystem`; what both say: `core/presentation`; data and offline queue: `core/data`. Check with `just mobile-check` (one command, needs macOS); `just mobile-format`, `just mobile-screenshots`.
9. Never launch the GUI interactively or raise windows; never kill processes by port (`lsof | xargs kill`).
10. Commits follow Conventional Commits (`CONTRIBUTING.md`); `just hooks` installs the checks. Secrets never go in the repository.
