# ADR 0034: Crash reports of the Mac app

**Status:** accepted (2026-12-04). TRK-189. Builds on ADR 0033 (the server's reports) and
`docs/sentry.md`, which gathers the rules of every surface.

## Context

A crash of the Mac app reaches us only if someone writes about it. Sentry can group crashes by
place and release, but the app runs on people's Macs with their issues on screen: a report must
say where the code stopped, not what the person was doing. Copies built by anyone else must send
nothing to us, and one Mac crashing at every launch must not spend the organisation's 5,000
errors a month.

## Decision

1. **Official builds only.** The DSN is built in (`option_env!("TRACKLET_SENTRY_DSN")`) by the
   release workflow, from `SENTRY_DSN_DESKTOP`. A build without it starts nothing and shows no
   switch. A debug build also reads the variable at run time, for the end-to-end test.
2. **The `sentry` crate (0.49.6) with its `minidump` integration.** Panics are reported by the
   app. Native crashes cannot be reported by the process that crashed, so `sentry::init` starts
   the binary a second time as the crash reporter, marked by an environment variable rather than
   an argument; it never returns from `init`, writes a minidump when the app crashes, sends it and
   exits when the app does. `main` starts reporting first, before any thread or window, and only
   for the window and `--crash-test`.
3. **What leaves: the server's filter and more.** `telemetry::errors::scrub` and its throttle
   (10 per kind per hour), then the home folder written `~` in every text and path, other
   accounts' `/Users/<name>` as `/Users/[user]`. No breadcrumbs, sessions, user, computer name or
   source context. At most 5 native crashes a day per Mac, counted in a file beside the minidumps:
   each crash is a new reporter process.
4. **Minidumps are accepted** although they hold stack memory the filter cannot reach. Sentry
   keeps only what it reads from them, with Store Native Crash Reports off, and a scrubbing rule
   replaces usernames in paths read from them.
5. **A switch, on by default** (Quentin's decision): Preferences, Privacy, "Send crash reports",
   with a line saying what is sent. The app reads it in memory; the reporter reads the saved
   preferences again before sending, so turning it off holds at once in both processes.
6. **Symbols.** A `desktop-release` profile builds with line tables split into
   `tracklet.dSYM` (`split-debuginfo = "packed"`); the shipped binary carries none.
   `mac_release.sh` checks the dSYM is the binary's (same UUID) and keeps it out of what is
   published. The `mac` job uploads it to `tracklet-desktop` and fails when the app reports
   crashes but the upload fails: those reports could not be read.

## Alternatives considered

- **Apple's own crash reports** (Xcode Organizer): only for App Store and TestFlight apps, and only
  from people who share them with developers.
- **Panics only**: simpler, and no memory leaves the Mac, but crashes in the window system,
  Metal or `unsafe` code are not panics and would go unseen.
- **Dropping events that quote text** instead of masking it: we would lose the place of the crash
  too.
- **Uploading source context**: better reports, but our code would be stored at Sentry for little
  gain over file and line.

## Consequences and limits

- A second process per running app (a few MB), shown as `Tracklet Crash Reporter`.
- A panic that unwinds into the system (an AppKit callback) also aborts the app: it can arrive
  twice, as a panic and as a native crash.
- The DSN is readable in the app: anyone could send events to it. The throttle, the daily cap and
  Sentry's inbound filters and spike protection are the guard.
- Not covered by the Linux CI: the end-to-end test (`crates/desktop/tests/crash_reports.rs`) runs
  on macOS only. A notarized build with the updater is tested by hand on a beta release.
