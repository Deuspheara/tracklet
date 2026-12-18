# Developing Tracklet

How to build, run and check the code. Tracklet is a fast, keyboard-first, local-first issue tracker for teams and AI agents (Rust + GPUI): every change applies locally at once, works offline, and converges across clients in real time. For an overview, see the [README](../README.md).

## Run it

`just demo` does everything at once (Docker, server, demo data the first time, app signed in); `just demo-stop` stops its server. Step by step:

```
just up && just migrate && just seed     # infra + schema + 10,000-issue demo workspace
just server                              # API + sync gateway on localhost:8080 (DEV_AUTH=1)
just desktop                             # sign in as ada0@demo.test (TRACKLET_EMAIL=… to skip the login screen)
```
Prerequisites: Docker, [`just`](https://github.com/casey/just), Rust ≥ 1.96 (GPUI 0.3.14 needs it; developed on 1.100), a Metal toolchain on macOS. First builds take several minutes (GPUI).

**Linux build dependencies for GPUI** (also installed in CI): `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype-dev libvulkan-dev libasound2-dev libssl-dev pkg-config cmake clang libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`.

## Apps

| App | Where | Start |
|---|---|---|
| Desktop (macOS, Linux) | `crates/desktop` | `just desktop` |
| Browser | `apps/web` ([README](../apps/web/README.md)) | `just web` |
| iOS and Android | `apps/mobile` ([README](../apps/mobile/README.md)) | `just mobile-check` |
| Server and worker | `crates/server`, `crates/worker` | `just server` |

The installed desktop app opens `tracklet://` links, such as the button of a sign-in email. Coding agents connect through MCP (`scripts/mcp_install.sh`; `deploy/README.md`, "Coding agents").

## macOS app
`just bundle` builds `target/bundle/Tracklet.app`; `just install-app` also copies it to `~/Applications`. Built that way it is ad-hoc signed (for this machine). Releases for other people are signed, notarized and update themselves: [mac-release.md](mac-release.md). The app handles `tracklet://` links (issues, projects, views, cycles, teams; invitations ask first) and posts clickable system notifications once "desktop notifications" is on in Settings.

An app started from Finder sees no shell variables. The bundled app (only) reads them from `~/Library/Application Support/tracklet/launch.json` (all keys optional; a set environment variable wins):
```json
{ "server": "https://tracklet.example.com", "profile": "work", "workspace": "acme" }
```
Without `server`, the app returns to the server last signed in to, else `http://localhost:8080`. Other keys: `email` (development sign-in on `DEV_AUTH` servers), `estimate_scale`, `branch_pattern`.

## Sign-in
Without the development login, people sign in by email: an 8-character code, or a link that opens the app (`tracklet://auth/…`, always confirmed first). Codes and links work once and expire after 15 minutes. Try it locally against Mailpit (http://localhost:8025): `BIND_ADDR=127.0.0.1:8080 cargo run -p server` without `DEV_AUTH`, then **Continue with email**. The app bundle keeps the session token in the Keychain (other builds in an owner-only file); **Log out** is in the workspace menu and the command menu. A server with `DEV_AUTH` refuses to start unless it listens on loopback.

Server settings for email: `SMTP_HOST`, `SMTP_PORT` (587 STARTTLS, 465 TLS), `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM`, `SMTP_TLS` (`auto`), `SMTP_CA_FILE`, and the same under `SMTP_FALLBACK_` for a second server used when the first fails; who may sign up: `SIGNUP_ALLOWED`; behind a proxy: `TRUSTED_PROXY_HOPS=1`. Links that open the phone apps: `APPLE_APP_IDS`, `ANDROID_APP_CERTS` (see `deploy/env.example`). The oldest phone apps still answered: `MIN_IOS_APP`, `MIN_ANDROID_APP` (ADR 0024). Phones and browsers are mailed six digit codes, the desktop app eight characters; `AUTH_DIGIT_GUESSES_PER_DAY` (20) bounds guessing of the short form.

## Hosting
[deploy/README.md](../deploy/README.md): HTTPS, backups and restore, upgrades. You provide a server, a domain and SMTP credentials.

## GitHub
Settings, GitHub connects a signed webhook: pull requests, branches and commits show on the issues they name and move them, per team. A server on your own computer publishes a webhooks-only listener, never its main port ([deploy/README.md](../deploy/README.md#github)).

## Try it
- Two windows as different users: `scripts/demo_two_users.sh` (uses `TRACKLET_PROFILE` to keep sessions and local databases apart).
- Offline/bad network: point a client at the proxy — `TRACKLET_URL=http://localhost:18080 just desktop` — and change toxics at `http://localhost:8474`, or run `just chaos`.
- Agents: `python3 scripts/mcp_smoke.py` (drives the MCP server over stdio), `cargo run -p mcp --example triage_agent`, `just seed` writes their tokens to `.seed.json` (not committed). Point any MCP client at `target/release/tracklet-mcp` with `TRACKLET_TOKEN` (and `TRACKLET_URL`).
- Dev stack with 2 server replicas behind Caddy on :8081: `just up-full`. Mailpit (magic links) :8025, Grafana :3000, Jaeger :16686, Prometheus :9090.

## Commands
`just test` · `just lint` · `just sim` (1,000 seeds; `just sim-long` = 100,000) · `just bench` · `just chaos` · `just reset-db` · `just train-dict`

## Maintenance: rows from before the team checks
The server refuses writes that break team isolation, but rows written by older servers stay as they are. To find them, and then fix them:
```
server --repair-integrity                      # dry run: lists what is wrong, changes nothing
server --repair-integrity --apply              # fix it (add --workspace <id> for one workspace)
```
It uses the server's environment (`DATABASE_URL`, `NATS_URL`; in a checkout, `cargo run --release -p server -- --repair-integrity`). Run the dry run first, and back up the database before `--apply`: some fixes delete rows. Fixes go through the sync log, so connected and offline clients converge (without `NATS_URL`, within one heartbeat), and a second run finds nothing. The command never migrates the database or prints row contents.

| Found | Fix |
|---|---|
| comment, attachment, reaction, relation, milestone link, GitHub link or history outside its issue's team | moved to the issue's team; deleted if its author cannot read the issue |
| any of those whose issue is gone; a relation to a missing issue; a reaction to another issue's comment | deleted |
| reply to another issue's comment | made top level |
| issue with another team's status, cycle or label, or a non-agent delegate | matching status of its team; link removed |
| link to a row that no longer exists | cleared |
| notification about an issue its recipient cannot read (also after they left the team); triage state that is not its owner's | deleted |
| row visible to the wrong people | given to the right audience |

Not repaired: sub-issue and relation links someone made to an issue they could not read (the log does not say who could read what at the time).

## Keys
`C` create · `J/K` move · `X` select · `Enter` open · `A` assign · `S` status · `P` priority · `L` labels · `E` archive · `⌘K` palette · `⌘Z / ⇧⌘Z` undo/redo · `G I/M/V/B/P/C` go to inbox/my issues/team/board/projects/cycles · `⌃⇧D` debug panel · `⇧⌘L` theme. Override in `~/.config/tracklet/keymap.json` (format of `crates/desktop/keymap.default.json`).

## Docs
[Architecture](ARCHITECTURE.md) · [Code map](CODE_MAP.md) · [Code structure](CODE_STRUCTURE.md) · [Decisions](adr) · [Hosting](../deploy/README.md) · [Monitoring](monitoring.md) · [Releases](releases.md) · [Error reports](sentry.md) · [Contributing and CI](../CONTRIBUTING.md)

## Building your own copy
The release settings name the owner's hosted server, so change them before you give a build to
anyone:

| Setting | Where |
|---|---|
| Mac update feed and update key (a build would otherwise update itself to the owner's releases) | `SUFeedURL`, `SUPublicEDKey` in `packaging/macos/Info.plist` |
| Server a Mac release signs in to | `TRACKLET_DEFAULT_SERVER`, default in `scripts/mac_release.sh` |
| Server of the phone apps, and the links they open | `apps/mobile/androidApp/build.gradle.kts` and `AndroidManifest.xml`, `apps/mobile/iosApp/project.yml` and `TrackletApp.swift` |
| App identifiers and app group | `packaging/macos/Info.plist`, `scripts/bundle.sh`, `apps/mobile/iosApp/project.yml`, `apps/mobile/androidApp/build.gradle.kts` |
| The website's link previews | `og:image` in `website/*.html` |

The license ([LICENSE](../LICENSE)) gives no right to the name Tracklet or its logo.

## The website
`website/` holds the public pages; see its [README](../website/README.md).
