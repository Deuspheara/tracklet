# Tracklet web

The browser app: a static single-page app on the server's web API (`/api/web`). The desktop app
is a separate client with its own sync protocol; nothing here changes it.

## Run it

From the repository root, with Docker running:

```sh
just up        # Postgres, NATS, MinIO, mail catcher
just seed      # demo data (erases the development database)
just server    # the API on :8080, with the development sign-in
just web       # this app on http://localhost:5173
```

Sign in as `ada0@demo.test` with "Sign in without a code", or ask for a code and read it in the
mail catcher at <http://localhost:8025>.

Point the app at another server with `TRACKLET_API=http://127.0.0.1:8097 bun run dev`.

## Check it

| Command                                | What it does                                                                                            |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `bun run check`                        | lint, types, unit and component tests, design tokens up to date                                         |
| `bun run e2e:seed`                     | create and fill the browser tests' own database (once)                                                  |
| `bun run e2e`                          | build, then drive the app in a headless browser against a real server; leaves screenshots in `screens/` |
| `cargo test -p server --test it web::` | the API end to end                                                                                      |

First time for the browser tests: `bunx playwright install chromium`. `bun run e2e` leaves out the
slow checks tagged `@nightly` (the light theme's accessibility, the Tab walk, the phone fit, the
screen pictures), which the nightly workflow runs: `TRACKLET_E2E_NIGHTLY=1` runs just them, `=all`
everything.

## Where things are

```
src/
  api/          configuration and errors; generated/ is written from the server (never edit)
  app/          providers, router, query client
  routes/       one thin file per address: reads parameters, renders a feature
  features/     one folder per feature, with its components, hooks, rules and tests
  components/
    ui/         shadcn components (added with the shadcn CLI, restyled by the tokens)
    tracklet/   small pieces of this product: status and priority icons, avatar, pills, table
  lib/          pure helpers with no React and no API
  styles/       tokens.css and tokens.json are generated from the desktop theme
```

Features, one folder each: `activity`, `archive`, `auth`, `commands`, `cycles`, `dashboards`,
`documents`, `drafts`, `editor`, `favorites`, `files`, `help`, `import`, `inbox`, `initiatives`,
`insights`, `issue-commands`, `issue-detail`, `issues`, `labels`, `link-previews`, `palette`, `peek`, `presence`,
`projects`, `pulse`, `recurring`, `search`, `session`, `settings`, `shell`, `theme`, `triage`,
`undo`, `updates`, `views`, `workspace`.

## Commands and keys

What can be done to issues is listed once (`features/issue-commands/commands.ts`) and offered by
the keyboard, the command menu and the right-click menu; `menu.ts` holds the menu's order. A
screen says which issues it shows with `useIssueSubject`. Commands of the app are in
`features/commands/app-commands.ts`; a screen adds its own, with their keys, through
`useScreenCommands`, and they win over the app's. Keys come from the desktop's
(`crates/desktop/keymap.default.json`): `bun run keymap` writes `features/commands/keymap.gen.ts`,
`keymap.ts` reads it, and `bun run check` fails when it is out of date.

## Rules

- **Server data lives in TanStack Query**, nowhere else. Components read it with the generated
  options; no component calls `fetch`.
- **Rules are plain functions** in their own files (`rows.ts`, `document.ts`,
  `text-draft.ts`, `invalidation.ts`) and are tested without a browser. Hooks connect
  them to React and the network; components draw.
- **Routes stay thin.** Anything worth testing belongs in a feature.
- **Colours and sizes come from tokens.** Change `crates/ui/src/theme.rs`, then `bun run tokens`.
- **A change to the API** starts in `crates/server/src/web`, then `bun run api` regenerates
  `openapi.json` and the client. A server test fails if the committed description is stale.
- Files are `kebab-case`; a component file exports one main component.

## How it stays current

The server sends an event naming what changed and up to which point of its log
(`/api/web/workspaces/{id}/events`), and says the same point on every answer about a workspace
(`x-tracklet-cursor`). A query that already holds a change is not read again (`api/freshness.ts`);
while the stream is connected, the reads it covers stay current until it says otherwise.
`features/workspace/invalidation.ts` says what a change makes of each query: nothing, a few of
its rows (a renamed issue is put into the lists that show it) or all of it. **A kind of row that
a screen starts to show must be added there**: a read left out stays as it is until the page is
loaded again.

Screens read plain rows by kind (`useRecords`). Each kind is a query of its own, and those asked
for at the same moment are sent as one request (`api/record-batch.ts`), so a screen may show as
many kinds as it needs.

What it costs is held to `perf/web-budgets.json` (`bun run e2e budgets`).

## Filters and display options

A list sends the server a filter and display options in the JSON the desktop stores in saved
views and team defaults (`features/issues/filter/model.ts`, `display/model.ts`; the server reads
them in `web/issues/filter` and `display.rs`). The server filters, groups, orders and pages;
`features/issues/groups.ts` names headings the same way, so that a changed issue moves at once. A
new filter field or grouping is added in both places.

## Descriptions

The API sends rich text as the stored model itself: lines, each with a block kind and styled
spans. `features/editor/document.ts` converts them to the editor's document and back without
loss. A description is saved shortly after typing stops, naming the version it started from; if
someone else changed it meanwhile the server refuses and the page asks which text to keep.

## Error reports

`features/error-reporting`. At start the page asks the server where to report
(`/api/web/error-reporting`); a server without `SENTRY_WEB_DSN` says nowhere, and the Sentry SDK
is then never loaded. Otherwise reports go to this server (`/api/web/errors`), which passes them
on to its project, so the page still talks only to its own origin.

What is sent: uncaught errors and rejections, a screen that could not be shown (the root
`errorComponent`), and a quarter of the errors the query cache catches that are not `ApiError`
(refusals and lost connections are never sent; the server reports its own failures). At most ten
of a kind per tab an hour.

What a report holds (`filter.ts`, tested in `filter.test.ts`): it is rebuilt from an allowlist.
The address is the screen's route pattern (`/app/$slug/issue/$identifier`), never the address
bar, whose hash may hold a sign-in link. Messages are masked by the rules every Tracklet reporter
shares (`docs/sentry.md`; `scrub.ts`, proved by `crates/telemetry/tests/scrub_cases.json`):
addresses, tokens, secrets, URL queries and quoted text. Stack frames keep file, function and position; the browser and system
keep their names and major versions. No breadcrumbs, user, cookies, headers, request data,
sessions, tracing or replay.

The release is `tracklet-web@<workspace version>+<commit time>`. A build with
`TRACKLET_SOURCE_MAPS=1` makes source maps and needs no token; `bun run upload:sourcemaps`, with
`SENTRY_AUTH_TOKEN`, then uploads and deletes them (`deploy/README.md`, "Error reports of the
browser app"); none is served.

## Signing out

Sign-out, account deletion and a session found ended clear the query cache, the undo history and
the `tracklet.` keys of `localStorage` except the device's look (`features/session/forget.ts`);
other tabs of the browser are told. A new stored key is cleared unless it is listed there.

## Deploying

`deploy/ship_app.sh` builds the app for `/app/` (`bun run build:server`) and copies it to the
server, where Caddy serves it (`deploy/routes.caddy`) from the same origin as the API: the session
cookie and the origin check depend on that. Unknown addresses are answered with `index.html`.

## Not in the web app yet

Offline use; tabs (the browser has its own); starting a coding agent from an issue (it needs a
local terminal); subscribing to an issue (the desktop keeps that on the computer); hiding board
columns; and the carets of others inside a description. The "Web v2"
project in Tracklet keeps the list.
