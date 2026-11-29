# ADR 0020: the web client is the desktop app compiled to WebAssembly

Status: accepted for a proof of concept (TRK-42)

## Context

The plan for a browser client (TRK-42) assumed the desktop interface could not be reused. GPUI
now has a browser backend (Zed's `gpui_web`: one canvas, WebGPU with a WebGL2 fallback),
published as `gpui-pre-web` 0.3.14, the same snapshot as the `gpui-pre` we build on.

## Decision

- Build `crates/desktop` itself for `wasm32-unknown-unknown`: the same screens, `crates/ui`,
  `gpui-base` and the sync core. There is no second interface to keep in step.
- Single-threaded. GPUI's threaded mode needs nightly Rust and cross-origin isolation headers.
- What differs lives in `crates/desktop/src/platform/` (files, background requests, local
  database, file picker and downloads, links, notifications) and in
  `sync_client/src/runtime/{native,web}.rs` (socket, timers, persistence). A feature that cannot
  share an interface has a `cfg(target_family = "wasm")` where it is.
- `store_web` implements `LocalStore` over IndexedDB instead of compiling SQLite to WebAssembly:
  SQLite's durable browser storage needs a worker, which the single-threaded app does not have.
- Served as static files under `/app/` of the server's own origin (no CORS, no new hostname, no
  server change). `scripts/web_build.sh` builds them.

## Rules the browser adds

- `web_time::Instant` / `SystemTime`, never `std::time`'s: std's clock panics on wasm.
- Never subtract from `Instant::now()`: the browser clock starts at zero when the page loads.
- No `std::thread`, no `std::env::temp_dir`, no blocking `recv`: each panics.
- App files go through `platform::fs` (`localStorage`; small text only).
- Fonts: only bundled ones exist. A fallback (IBM Plex Sans) is loaded because GPUI panics when a
  font and all its fallbacks are missing.

## Several tabs

They share one database. The tab holding its Web Lock writes the synced rows and cursor; every tab
writes its own unsent changes; a tab that gets the lock later writes its whole copy. Signing in
or out reloads the other tabs.

## Links in emails

The mails link to the server's own pages (`/auth/open`, `/invite`). Where `/app/` answers, those
pages offer the browser app beside the desktop one: the browser first for an invitation and for a
sign-in asked from the browser (the web app sends `"client": "web"`, the link gets `?from=web`),
and only the browser on a touch screen. An opened invitation is kept for an hour so that signing
in through the mail's link (another tab) does not lose it.

## First load, later loads, no network

`web/boot.js` shows how much of the program has arrived. Once it runs, `web/sw.js` (a service
worker) keeps the page and its program, so later visits open without downloading them and also
without the network; the app then shows its local copy of the workspace. The page is asked from
the server first (4 s, then the kept one), so a new version is picked up on the next visit. The
worker touches only the files it lists, never the API. `sw.js` and `index.html` are published
after the files they name.

## Narrow windows

Below 640 px wide (the desktop window's minimum is 960) the sidebar closes on navigation, an
issue's properties sit under it (hidden while a keyboard leaves less than 560 px), the inbox shows
its list alone, and on a touch screen one tap opens an issue.

## Right click

Where the app has a menu, it shows; elsewhere the browser's own does (`platform::web`, ahead of
the engine, which cancels all of them). The browser sees one picture, so its menu has no text or
link actions (copy, paste, open in a new tab).

## What the browser build does not have

- Accessibility: a screen reader finds one sentence saying so, then an empty canvas. GPUI can
  build an AccessKit tree, but not in a browser: `gpui-pre` leaves its adapter hookup out of wasm
  builds (`cfg(not(target_family = "wasm"))` around `a11y_init` and `handle_a11y_action`) and
  `gpui-pre-web` 0.3.14 implements none of the three `a11y_*` platform methods. Supporting it
  means patching both crates (or upstream doing it) and mirroring the tree into ARIA elements.
- Browser text features (find in page, native selection, translation, extensions). Cmd-F / Ctrl-F
  opens the app's search.
- A drop target per view: GPUI's backend delivers no dropped files, so the page takes them and
  attaches them to the issue showing (or feeds a CSV import waiting for its file).
- Preview disk cache, system keychain: the session token is in `localStorage`, protected by the
  page's Content-Security-Policy.
- Phones: the main screens work (checked in Safari on an iOS simulator, no physical device, no
  Android); settings, the board and the roadmap are still laid out for a wide window.

## Cost

About 19 MB of WebAssembly, 5 MB with Brotli, on the first visit and after each new version. Most
of it is code from the libraries (GPUI, wgpu, the CRDT, text shaping, image formats) and the
bundled fonts; making it smaller means forking dependencies.
