# ADR 0021: the web app is its own React client on an HTTP API

Status: accepted

## Context

The browser proof of concept (ADR 0020, branch `web-poc`) compiles the desktop app to
WebAssembly. It draws into one canvas: no screen reader, no find in page or native text selection,
and about 19 MB of WebAssembly (5 MB compressed) after every release.

## Decision

- `apps/web`: a static single-page app in TypeScript (React, Vite, TanStack, shadcn). No Rust in
  the browser. The desktop app stays GPUI with its sync protocol.
- A separate API, `/api/web` (`crates/server/src/web`), described in OpenAPI from which the
  TypeScript client is generated. The public `/api/v1` that agents use is unchanged.
- Reads come from a per-workspace copy in the server's memory, brought up to date from the sync
  log before each read (`web/cache/`). Stored rows are binary blobs, so SQL cannot filter them.
- Writes go through the sync engine, so permissions, history, notifications and the desktop's
  live updates are the same for every client.
- Sign-in sets an `HttpOnly` cookie. Writes require the app's header and an own origin, and the
  web API grants no cross-origin access.
- Live updates are Server-Sent Events naming what changed; the page refetches it.
- Rich text travels as lines with block kinds and spans (the model of ADR 0014), not markdown,
  which cannot carry mentions and reads literal text as syntax.

## Consequences

- No offline use in the browser, and no simultaneous typing in a description: a save made from an
  outdated text is refused and the person chooses.
- Filtering and presentation rules exist twice, in the desktop app and in `web/`. A change to the
  data model must be carried to both.
- Each server process holds the workspaces it has served in memory. Move to query tables if that
  stops fitting.
- Production serving of the static files is still to be set up.
