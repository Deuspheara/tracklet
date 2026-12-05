# Web API cost

`web-budgets.json` holds what the web API may cost. Two checks enforce it:

- `cargo test -p server --test it web_budget::` — database statements per read of a workspace already
  in memory.
- `bun run e2e budgets` (in `apps/web`) — requests the browser app makes per scenario; the table
  it counted is written to `apps/web/screens/budgets.md`.

Latency and bytes depend on the machine and the data, so they are measured and reported, not
checked: `scripts/perf_web.sh` seeds a small and a large workspace, serves each with an optimised
build and runs `bench web` against it (statement budgets are checked there too).
