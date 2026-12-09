# ADR 0036: product rules are written once, in `crates/rules`

**Status:** accepted (2026-12-08). TRK-230, first stage. Amends ADR 0021, 0023 and 0025 for rules
only: screens, the web API and sync stay as they decide. Follows the plan Quentin approved
(`plans/trk-230-plan.md`).

## Context

The same rules are written in several apps: filters in the desktop app and in the server, typed
dates and the inbox's Priority tab in the desktop app and again in the web app. Nothing checks that
the copies agree.

## Decision

1. `crates/rules` holds the rules that must be the same everywhere. It is pure (no IO, no clock,
   no interface) and depends on none of our crates, `model` included, so that it stays small enough
   to ship to a browser and a phone.
2. Rust code uses it directly. The web and phone apps will call it through one function that takes
   and returns JSON (WebAssembly in the browser, the C interface on phones), not through generated
   bindings. A rule the server already applies for them (`/api/web`) stays on the server.
3. A rule's expected answers are in `crates/rules/cases/*.json`. Each binding runs them too.
4. Rules move one at a time. Where two copies disagree, which one is right is decided before they
   are merged.

## Consequences

- A change to a shared rule is made once and reaches the desktop app and the server together; the
  web and phone apps follow when they are bound to the crate.
- The web and phone builds will need a Rust toolchain, and the phone apps grow by the library.
- Screens, local storage and sync are still written for each app.
