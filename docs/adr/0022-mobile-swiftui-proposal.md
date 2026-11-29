# ADR 0022: Mobile approach on top of the `ffi` crate

**Status:** superseded by [ADR 0023](0023-mobile-app-kmp.md) (2026-11-27). It was never accepted. First filed as 0021, a number the web app's record also has.

## Context
The mobile app planned first is small (TRK-46): inbox, my issues, quick capture. The sync core
(`model`, `protocol`, `sync_client`) is Rust with no GUI dependency, and the desktop interface is
GPUI. Today `ffi` is a smoke test: it exports the schema hash, the protocol version and a `Core`
that can only report its cursor and pending count. It does no IO.

## Options
| Option | For | Against |
|---|---|---|
| A. Native UI (SwiftUI, later Compose) over UniFFI | Platform text input, accessibility, share sheet, widgets and notifications come with the platform | A second interface to write, and a third for Android |
| B. The GPUI interface on the phone | One interface | No mobile backend found in the GPUI release we use. The community [gpui-mobile](https://docs.rs/crate/gpui-mobile/0.1.0) 0.1.0 calls itself early and depends on unpublished upstream crates. Our screens are laid out for a wide window |
| C. The web client in the phone browser | Exists as a proof of concept | One canvas: no accessibility tree, browser keyboards and selection do not work as usual (see ADR 0020), 5 MB first load |
| D. React Native or Flutter over the core | One mobile interface for both systems | A third interface language plus a bindings layer; platform features arrive through plugins |

Upstream mobile support in GPUI was not checked beyond one web search; look again before ruling
B out for good.

## Proposal
**A, iOS first, in SwiftUI.** All IO stays in Rust so Swift only draws:

- `ffi` runs `sync_client`'s runtime (WebSocket, bootstrap, outbox) and `store_sqlite`, and
  exports: connect with a server address and token; the inbox and my-issues rows as plain records;
  a change callback; and the few writes needed (create an issue, change status, mark read).
- Rows are shaped in Rust. Rules the desktop keeps in `crates/desktop/src/data` that mobile needs
  move to a crate both use, instead of being written twice.
- Sign-in reuses the emailed code; the token goes in the keychain.

The scope is three screens, so the cost of a second interface is small while the platform gives
what a phone app is judged on. Android can follow with Compose over the same `ffi`.

## To check first (not verified)
1. `sync_client` with `tls` and `store_sqlite` build for `aarch64-apple-ios` (the TLS provider
   needs a C toolchain). No iOS Rust target is installed on the development machine.
2. Running on a device needs an Apple developer account (as TRK-51 does for the Mac app).
3. Push notifications need a server sender (APNs), which does not exist; until then the app shows
   what is new when opened, and email covers the rest.

## Consequences
TRK-46 starts with the `ffi` surface and its tests, which run on the Mac without a phone.
