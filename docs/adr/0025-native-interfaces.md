# ADR 0025: each phone app has its own interface, over shared Kotlin

**Status:** accepted (2026-11-28). Replaces the one interface of [ADR 0023](0023-mobile-app-kmp.md);
the rest of it stands.

## Context

The apps shared one interface drawn by Compose Multiplatform. On iOS only the tab bar and the
sheets were the system's: buttons, menus, lists and cards imitated them, and did not look or
behave like iOS. ADR 0023 named SwiftUI over the same `core` modules as what to do if Compose did
not feel right there.

## Decision

- iOS' interface is SwiftUI (`iosApp/Tracklet`), Android's is Jetpack Compose.
- Everything below the interface stays shared Kotlin: model, network, database, data, **and the
  view models** with their states. A screen of either app draws a state and sends what the person
  does back.
- What both interfaces say or arrange (dates, list headings, choices of a property, labels, how a
  text falls into blocks, the editor's changes) is in `core:presentation`, which has no interface
  toolkit.
- The iOS framework holds no Compose. Swift reads it through
  [SKIE](https://skie.touchlab.co): flows are `AsyncSequence`, enums and sealed types are Swift
  enums, suspending functions are `async`. Its analytics are off.
- iOS builds the same layout with the system's parts (navigation bars, lists, menus, sheets,
  search, the keyboard's autofill), so that Liquid Glass comes with them. Icons are SF Symbols,
  but for the status and priority glyphs, which are Tracklet's. Colours stay the desktop theme's.
- Android is Material 3 Expressive in the desktop theme's colours, with solid surfaces and no
  imitation of glass; the floating bar at its foot stays our own.

## Modules

`core:presentation` depends on `core:model` alone. A feature's view models are its `commonMain`;
its Android screens are its `androidMain`. `core:designsystem` and `core:testing` are Android's
only. The module rules of ADR 0023 otherwise stand.

## Rejected

| Option | Why not |
|---|---|
| Keep Compose and place UIKit views where it matters (as the system menu was) | Each native part is a bridge of its own, drawn over or under the canvas |
| Native logic too, Swift beside Kotlin | The data layer, offline queue and view models twice, and every feature twice |
| Kotlin's own Swift export | Alpha in Kotlin 2.4 |

## Consequences

- A screen is written twice, and a change of what it shows reaches each app on its own.
- Screenshot tests draw Android's screens only. iOS' screens have no picture tests yet; its logic
  is tested on the simulator with the shared code.
- A change of a view model's state or of an exported type can break the Swift build, which
  `just mobile-ios` finds.
- A SKIE release must support the Kotlin version before Kotlin is updated.
