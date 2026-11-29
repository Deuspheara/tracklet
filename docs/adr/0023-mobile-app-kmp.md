# ADR 0023: the mobile app is Kotlin Multiplatform on the web API

**Status:** accepted (2026-11-27). Supersedes the proposal in [ADR 0022](0022-mobile-swiftui-proposal.md).
Its one shared interface is replaced by [ADR 0025](0025-native-interfaces.md) (2026-11-28).

## Context

Tracklet needs an iOS and an Android app. The server already has
an HTTP API for its browser client (`/api/web`, [ADR 0021](0021-web-app.md)), described in
OpenAPI, which applies permissions, filtering and grouping on the server and carries rich text as
lines of blocks. The desktop app uses a different path: the sync protocol (MessagePack and zstd,
Loro rich text) with the whole workspace on the device.

## Decision

- One Kotlin Multiplatform app in `apps/mobile`, with its interface in Compose Multiplatform.
- It talks to `/api/web` over Ktor. No Rust on the phone and no use of the sync protocol.
- Local data is in Room, which is what screens read; the network writes into it. Offline writes
  go through an outbox with idempotency keys.
- Koin for dependency injection, Navigation 3, AndroidX ViewModel with one `StateFlow` each.
- One design on both systems, from the desktop theme's tokens: a floating bar with search apart, actions at the top right.
  Android uses Material components and behaviour where they are the better experience (split
  button, bottom sheet, ripple, system back), restyled with those tokens: solid surfaces, no
  Liquid Glass or imitation of it, no wallpaper colour. iOS keeps the system tab bar, which
  brings Apple's own material.

## Modules

| Module | Holds | May depend on |
|---|---|---|
| `core:model` | plain types | nothing |
| `core:network` | Ktor client, transport types | `core:model` |
| `core:database` | Room | `core:model` |
| `core:data` | repositories, sync, outbox | the three above |
| `core:designsystem` | tokens, components | `core:model` |
| `feature:<name>` | ViewModels and screens | `core:model`, `core:data`, `core:designsystem` |
| `shared` | puts the app together, builds the iOS framework | any `core` and `feature` |
| `androidApp` (and `iosApp`, an Xcode project) | entry points, platform integrations | `shared`, `core:designsystem` |

A feature never depends on another feature. Transport and database types do not leave their
module. A use-case class is added only when logic is shared or worth testing on its own. A build
check (`checkModuleRules`) fails when a module declares a dependency the table does not allow.
`core:database` arrives with local storage (TRK-153).

## Rejected

| Option | Why not |
|---|---|
| The Rust sync core through Kotlin bindings | Full offline use, but third-party multiplatform bindings that lag UniFFI, and a Rust cross build in both apps |
| A Kotlin copy of the sync protocol | Repeats compression, rich-text merging and the sync engine, and the server refuses older clients when an existing model changes, which installed apps cannot follow quickly |
| SwiftUI now, Compose later (ADR 0022) | Every screen written twice |

## Consequences

- Offline use is what has been cached plus queued writes, not the whole workspace.
- `/api/web` gains a second client that updates late: it needs bearer sign-in, safe retries,
  additive changes only and, later, push (Tracklet project "API speed and native clients").
- If the iOS trial shows that Compose does not feel right there, iOS gets a SwiftUI interface over
  the same `core` modules.
