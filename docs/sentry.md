# Sentry: Tracklet's own error reports

Tracklet reports its own errors to Sentry (EU region). This page
is about that. Connecting a workspace to Sentry, the connector, is in
[`sentry-connector.md`](sentry-connector.md); its server setup is in `deploy/README.md` ("Sentry")
and ADR 0032.

Nothing here turns reporting on by itself. A surface sends nothing without its DSN: the server
and the browser app only on a server whose `.env` names one; the Mac and phone apps only when
built by the release workflow, which has the project's DSN.

## Projects

One project per surface. All share the organisation's quota.

| Project | What reports | DSN from |
|---|---|---|
| `tracklet-server` | the server and the worker | `SENTRY_DSN` in the server's `.env` |
| `tracklet-web` | the browser app (`apps/web`) | `SENTRY_WEB_DSN` in the server's `.env`, handed to the page at run time |
| `tracklet-desktop` | the Mac app | `SENTRY_DSN_DESKTOP`, built into official builds |
| `tracklet-ios` | the iPhone app | `SENTRY_DSN_IOS`, built into official builds |
| `tracklet-android` | the Android app | `SENTRY_DSN_ANDROID`, built into official builds |

## Releases and environments

Every event names its release:

```
tracklet-<surface>@<version>+<build>       e.g. tracklet-desktop@0.2.0-beta.3+1796400000
```

- `<surface>`: `server`, `web`, `desktop`, `ios` or `android`.
- `<version>`: the workspace version (`Cargo.toml`), betas included (`0.2.0-beta.3`). The phone
  stores take `0.2.0` only, so the phone apps are given the full version by the build.
- `<build>`: the time of the commit in Unix seconds, the same number the apps update by. It only
  grows, so Sentry orders two releases of the same version correctly. A commit hash would not.

The server also tags each event `commit` with the 12-character commit its image was built from.

`crates/telemetry/src/release.rs` makes these names for Rust (`Release::server_from_env`,
`release_name`); `scripts/sentry_release.sh` makes them for CI and the web build. A test holds
the two together.

| Surface | Where the build number comes from | Environment |
|---|---|---|
| Server, worker | `TRACKLET_BUILD` and `TRACKLET_COMMIT`, written into the image by `deploy/ctl.sh` (from `deploy/BUILD`, which `deploy/ship.sh` writes, or from git) | `SENTRY_ENVIRONMENT`, `production` when unset, even when the server runs a beta version |
| Browser app | the web build (`deploy/ship_app.sh`) | `SENTRY_ENVIRONMENT` of the server that serves it |
| Mac, iPhone, Android | the release workflow: `TRACKLET_SENTRY_RELEASE` and `TRACKLET_SENTRY_ENVIRONMENT` during the build | `beta` from a `-beta.` tag, else `production` |

`development` is for a build someone gives a DSN to by hand; nothing sets it for you.

The release workflow also records each app release in Sentry: it creates it, marks it released
and records a deploy to its environment (`scripts/sentry_release.sh finalize`). That step is
skipped without `SENTRY_AUTH_TOKEN` and never fails a release.

The phone builds also send what names their frames (`scripts/sentry_release.sh symbols`), with the
same guard: the Android build's R8 mapping (`sentry-cli upload-proguard`; Sentry knows it by a
UUID of its contents, which the build also writes into the app, `SentryMappingId` in
`apps/mobile/androidApp/build.gradle.kts`), and the iOS archive's dSYMs, without sources. The
Mac build sends its `tracklet.dSYM` the same way, but that step fails the release when the app
reports crashes and the upload fails, or there is no token, since its reports could not be read
(ADR 0034).

Server and browser deploys are not recorded: their releases appear with their first event.

## What leaves a device

The SDKs are set up to send little:

- `send_default_pii` off. No request bodies, cookies, headers, users, local variables, session
  replay or performance traces.
- **No breadcrumbs at all**, on every surface.
- Errors only. On the server, a `tracing` layer turns `error!` events into reports, and panics
  are reported too.

### The Mac app

Official builds only (the DSN is built in by the release workflow), with **Send crash reports**
in Preferences, under Privacy, on unless turned off. Turning it off holds at once, for the app and
for the crash reporter. Builds without a DSN show no switch and send nothing.

- **Panics**, reported by the app, and **native crashes**: a second copy of the app, the crash
  reporter (`Tracklet Crash Reporter` in Activity Monitor), writes a minidump of the crashed app
  and sends it. A minidump holds the crashed threads' registers and stack memory, which this
  filter cannot reach; Sentry reads the stack from it, and with **Store Native Crash Reports**
  off (see "Sentry settings" below) the minidump itself is not kept.
- The same filter as the server, then the home folder written `~` everywhere in the event (frame
  and library paths included) and `/Users/<name>` of any other account `/Users/[user]`.
- No computer name, sessions, breadcrumbs or user. At most 10 events of a kind per hour, and at
  most 5 native crashes a day from one Mac (counted in the app's cache folder).
- `tracklet --crash-test panic|native` crashes on purpose, to see a report arrive.

Then a `before_send` filter on every surface applies the rules below. The Rust filter (server,
worker, Mac), the TypeScript filter (browser app) and the Kotlin filter (phone apps) all run one
table of cases, `crates/telemetry/tests/scrub_cases.json`, so they cannot drift apart.

### Removed

- `request`, `user` and `extra`, whole.
- `breadcrumbs` (none should be recorded; removed again in case).
- `server_name`: on the Mac it is the computer's name.
- `contexts`, except `os`, `runtime` (the Rust SDK names it `rust`), `device` and `app`; from
  `device`, the name. On the server, the `error` field of an `error!` call is masked and added
  to the message (`<message>: <error>`); its other fields are removed with their context.
- The user's IP address: never sent, and Sentry is told not to store one (see "Sentry settings" below).

### Masked

In the message, the formatted log entry and its parameters, each exception's value and the
values of tags:

| What | Becomes |
|---|---|
| The user and password of a URL (`postgres://user:pass@host`) | `postgres://[secret]@host` |
| The query and fragment of a URL, any scheme | cut off: `https://host/path?[query]` |
| `Bearer <anything>`, `Basic <anything>` | `Bearer [token]`, `Basic [token]` |
| A `name=value` secret: a name ending in token, secret, password, key, code, signature, auth, session, cookie, ... | `password=[token]` |
| A Tracklet secret: `tl` and letters, or `agt`, `pat`, `inv`, `ml`, `slk`, `ghc`; `_`, then 16 or more letters, digits, `_` or `-` | `[token]` |
| A provider's token (GitHub `ghp_`/`github_pat_`, GitLab `glpat-`, Slack `xox?-`, Sentry `sntrys_`/`sntryu_`, Anthropic `sk-ant-`) | `[token]` |
| A JSON web token (`eyJ...` in three dot-separated parts) | `[token]` |
| An email address | `[email]` |
| An IPv4 or IPv6 address | `[ip]` |
| A Postgres key detail, `Key (column)=(value)` | `Key (column)=([text])` |
| Quoted text: between `"..."`, `“...”`, `‘...’`, `«...»`, or `'...'` not part of a word | the quotes kept, the text `[text]` |
| 32 or more hex or base64 characters in a row, with a digit | `[secret]` |

The rules apply in this order. UUIDs stay, even inside a longer run: they are ids, needed to find
the record. A `’` followed by a letter is an apostrophe (`don’t`), not the end of a quote.

Text between backticks stays: Rust errors quote names from the code that way (`` missing field
`issue` ``), never what a person typed.

Quoted text is masked, not dropped: the event still says what failed and where. The browser app
also cuts URLs to route patterns (`/issue/$id`) before these rules run.

### The table of cases

`crates/telemetry/tests/scrub_cases.json`:

```json
{
  "cases": [
    {
      "name": "an email in an exception value",
      "event": { "exception": { "values": [{ "type": "Error", "value": "no account for ann@example.com" }] } },
      "expected": { "exception": { "values": [{ "type": "Error", "value": "no account for [email]" }] } }
    }
  ]
}
```

Each case gives an event as Sentry's JSON and the event the filter must return. It holds at least
one case for each line of the two lists above, plus: an event with nothing to remove comes out
unchanged; a release, environment and `commit` tag come out unchanged.

## The phone apps

`apps/mobile/shared/src/commonMain/kotlin/app/tavren/tracklet/shared/crash/`:

- The Kotlin Multiplatform SDK (`sentry-kotlin-multiplatform`), which runs Sentry's Android SDK
  and, on iOS, Sentry Cocoa: the app takes it through SwiftPM at the version the Kotlin SDK is
  built against (`iosApp/project.yml`); the iOS tests link the same version.
- A build reports only when the release workflow gave it a DSN (`SENTRY_DSN_IOS`,
  `SENTRY_DSN_ANDROID`), its release and its environment. Other builds report nothing and show no
  switch.
- **"Send crash reports"** in Settings, on by default, kept by the phone (not the account).
  Turned off, the SDK stops at once and reports not yet sent are deleted.
- Sent: crashes and errors, and Android's freezes (ANRs). Not sent: iOS hangs and watchdog
  terminations, sessions, breadcrumbs, traces, screenshots, view hierarchies, failed requests.
- The filter works on the event as Sentry's JSON (`Scrub.kt`). On Android the event goes to JSON
  and back; on iOS what the filter masks or removes is written back to Cocoa's event, since the
  Kotlin SDK's own copy of an event does not carry exception texts back on iOS.
- The throttle is the server's (10 of a kind, 60 in all an hour), and a phone sends at most 30 a
  day, counted across launches: a crash at each launch would otherwise send 10 a launch.

## Sentry settings

The organisation's own switches, which the privacy behaviour above depends on. Set them in Sentry
(Organization Settings, Security & Privacy, unless noted):

- **Require Data Scrubber** and **Require Using Default Scrubbers**: on.
- **Prevent Storing of IP Addresses**: on.
- **Store Native Crash Reports**: off (the default).
- In `tracklet-desktop` (Project Settings, Security & Privacy, Advanced Data Scrubbing): a Replace
  rule for `@userpath` in file paths, from all fields. It covers paths that Sentry reads out of a
  minidump, which the app's own filter never sees.
- **Spike protection**: on for every project. Inbound filters: on for browser extensions, legacy
  browsers, localhost and, for `tracklet-web`, web crawlers.
- `tracklet-web` **Allowed domains** (Project Settings, General, Client Security): the domain of
  your server, not `*`.

## Quota

A Sentry organisation has a monthly error quota. Once it is spent, Sentry drops every further
event until the month ends. What keeps a project under it:

| Guard | Where |
|---|---|
| At most 10 events of one kind per hour per process | the server's and the apps' SDK setup |
| At most 30 events a day per phone | the phone apps |
| Handled errors of the browser app sampled at 0.25 | the browser app's SDK setup |
| No DSN, no events: self-hosted servers and local builds send nothing | settings |
| Inbound filters, set per project in Sentry: dropped events do not count | Sentry, per project |
| Allowed domains on `tracklet-web`: its DSN, public in every page, is refused elsewhere | Sentry, `tracklet-web` |
| Spike protection | Sentry, per project, where the plan offers it |

## Secrets and settings

| Name | Where | What |
|---|---|---|
| `SENTRY_AUTH_TOKEN` | GitHub environment `release` | an organisation token (`org:ci`): records releases and uploads the Mac app's debug information (`tracklet.dSYM`) and the phone builds' R8 mappings and dSYMs. It names the organisation and its region, so nothing else is needed |
| `SENTRY_DSN_DESKTOP`, `SENTRY_DSN_IOS`, `SENTRY_DSN_ANDROID` | GitHub environment `release` | built into the official apps |
| `SENTRY_DSN` | the server's `.env` | the server and the worker |
| `SENTRY_WEB_DSN` | the server's `.env` | handed to the browser app |
| `SENTRY_ENVIRONMENT` | the server's `.env` | optional, `production` when unset |

`scripts/ci_secrets.sh sentry` stores the four `release` values, asking for each without
showing it; an empty answer keeps what is stored. The connector's `SENTRY_URL` and
`SENTRY_CLIENT_*` are different settings. Never run `sentry-cli` on the server: it reads
`SENTRY_URL` too.
