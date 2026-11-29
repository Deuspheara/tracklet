# ADR 0024: `/api/web` keeps working for installed apps

**Status:** proposed (2026-11-27). Amends [ADR 0021](0021-web-app.md), which made the API for one
client deployed with the server.

## Context

The browser app is replaced by the deploy that changes the server. The phone apps
([ADR 0023](0023-mobile-app-kmp.md)) are installed: a person may run last season's version
against today's server. The desktop app has its own protocol and compatibility rules.

## Decision

**One API, changed by adding.** `/api/web` serves the browser and the phones. A change may add
operations, optional parameters and body fields, answer fields, and answer values. It may not
remove or rename one, make an optional input required, narrow a type, drop an accepted value, or
stop sending (or start sending null for) a field that was always there. Clients ignore fields and
values they do not know, and treat an unknown number or kind as the plain one.

`scripts/api_compat.py` compares `apps/web/openapi.json` with the commit a change starts from and
fails CI on a break. It reads the description only: a change of meaning with the same shape is
still the author's to see.

**Apps say what they are.** An installed app sends `x-tracklet-client: <ios|android>/<version>`.
The server can be given the oldest version it still answers for each system (`MIN_IOS_APP`,
`MIN_ANDROID_APP`); an older app is answered `426 {"error":"update required"}` on every
`/api/web` route and shows that it must be updated. A request without the header, or one that
cannot be read, is answered.

**Retiring something**, when keeping it costs more than it is worth:

1. Mark it deprecated in the description and ship an app that no longer uses it.
2. Wait at least 90 days after that app is available to everyone.
3. Raise the two minimum versions to it.
4. Remove it, adding the check's findings, one per line, to `scripts/api_retired.txt` with a
   comment saying which version made it unused.

A security fix may skip the wait; step 3 may not be skipped.

## Consequences

- Dead fields stay for a while, and a rename is an addition followed by a removal.
- A phone app older than this ADR sends no version and cannot be turned away; there is none
  released to anyone but the author.
- Signing in with a device token is part of the same contract: `web/session.rs` answers a token
  only to a request that names a device and has no origin, and `/api/web/devices` ends one.
