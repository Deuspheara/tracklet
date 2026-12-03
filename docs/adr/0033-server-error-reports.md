# ADR 0033: Error reports of the server and worker

**Status:** accepted (2026-12-03). TRK-186. The browser app's reports (TRK-187) and the release
names, environments and Sentry-side limits (TRK-188) follow the same rules; `docs/sentry.md`
gathers them.

## Context

We learn of server errors from Grafana's "Recent errors" panel and alerts, after the fact and
without a stack. Sentry groups errors, keeps the stack and ties them to a release. But a server
holds people's issues, comments and addresses, and an error text can quote any of them; the free
Developer plan allows 5,000 errors a month shared by all our projects; and anyone else running a
Tracklet server must send nothing to us.

## Decision

1. **Off unless `SENTRY_DSN` is set.** The setting lives in the server's `.env`, never in the
   code or the image. Self-hosters send nothing unless they set a DSN of their own. Quick flags
   (`--healthcheck`, `--openapi`, …) never start it.
2. **What is sent: `error!` events and panics.** The `sentry` crate (0.49, no default features:
   backtrace, contexts, panic, tracing, reqwest with rustls) with its `ErrorLayer` behind a
   per-layer `ERROR` filter, so `warn!` and below and every span never reach it, whatever
   `RUST_LOG` says. No breadcrumbs (`max_breadcrumbs = 0`, and a `before_breadcrumb` dropping
   all), no sessions, traces, logs or metrics, `send_default_pii` off. Errors that `main`
   returns at start (bad settings) are not reported: they are in the container's log.
3. **`before_send`: throttle, then scrub** (`telemetry::errors`).
   - Throttle, per process, in fixed one-hour windows: at most **10 events per kind** and **60
     in all**; at most 256 kinds remembered. A kind is the `error!` call's file and line, or a
     panic's file and line (noted by a hook around Sentry's: inlined stack frames lose their
     crate's name), or else the event's type.
   - Removed: `request`, `user`, `extra`, `modules`, breadcrumbs, `transaction`, `culprit`,
     the server name, every context but `os`, `runtime`/`rust`, `device` (without its name) and
     `app`, the event's tracing fields (the `error` field is first added to the message:
     `<message>: <error>`), and frames' variables and source lines. Tags stay with masked
     values; `commit` and `component` (`server` or `worker`) are added.
   - Masked, in the message, the log entry, exception values and tag values (`errors::mask`),
     the rules and placeholders of docs/sentry.md ("Masked"), the same in every surface: a URL's
     credentials, query and fragment, `Bearer`/`Basic` credentials, `name=value` secrets,
     Tracklet's own and providers' token shapes, JWTs, email and IP addresses, Postgres
     `Key (column)=(value)` details, quoted text (usually what a person typed), then any run of
     32 or more hex or base64 characters with a digit. UUIDs stay: they are ids, and needed to
     find the record. The event is masked, never dropped, so the error is still seen.
   - The masking cases are one file, `crates/telemetry/tests/scrub_cases.json`, read by the Rust
     tests and by the browser app's, so the two filters agree.
4. **Names.** Release `tracklet-server@<workspace version>+<commit time in Unix seconds>`, the
   same build number the apps use (`telemetry::release`, shared with the apps' builds); tag
   `commit` with the 12-character hash; tag `component`, `server` or `worker` (the server name,
   the host's, is never sent); environment `SENTRY_ENVIRONMENT`, default `production`
   (production stays `production` even on a beta version). `deploy/ctl.sh` passes the commit's
   time and hash as build arguments, so they are baked into the image and an image restored by
   `ctl.sh restore --version` still names its own release. `deploy/ship.sh` writes the time to
   `deploy/BUILD` next to `deploy/VERSION`.
5. **Stacks without uploads.** The image is built with a `server` Cargo profile (`release` with
   `debug = "line-tables-only"` for our crates, none for dependencies): the SDK reads function,
   file and line inside the process. Dependencies' frames keep their function names only.
   Release CI never builds the server (it is built on the host, `deploy/ctl.sh`), so debug files
   uploaded from CI would not match; uploading from the host would need a Sentry token there.
   No token, no `sentry-cli` for the server.
6. **Started before the async runtime**, on the main thread, as Sentry asks: every thread then
   reports to the same client. The guard sends what waits (at most 2 s) when the process ends.
7. **`server --send-test-error`** (`ctl.sh test-error`) sends one report and prints its id, to
   check a DSN after a deploy.

## Consequences

- One more place where server data can go: only error texts, masked; the rules above are the
  contract, and `crates/telemetry/tests/errors.rs` checks the bytes that leave the process
  against a stand-in for Sentry. Masking is a heuristic: a text it does not recognise as personal
  could still pass. A privacy page, when one exists, lists Sentry (EU region).
- A process that keeps crashing and restarting gets a fresh throttle each time: the per-key rate
  limit in Sentry (TRK-188) is the guard for that.
- The image grows from 181 MB to 494 MB (measured 2026-12-04; each binary about 230 MB instead
  of 70), and the first build after this change rebuilds every dependency. Line tables of every
  dependency made it 860 MB. Compressing the debug sections (236 MB) was rejected: the reporter
  unpacks them on the heap at the first report, and a container limited to 128 MB was killed
  (the worker's limit is 256 MB); uncompressed, a report works under 48 MB. `ctl.sh` keeps one
  image per version, so old ones need pruning on a small disk.
- The `telemetry` crate gains a `sentry` feature; the desktop and bench builds leave it off.
