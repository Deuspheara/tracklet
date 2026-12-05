# Tracklet mobile

The iOS and Android apps: shared Kotlin Multiplatform on the server's web API (`/api/web`) with
the screens' logic, and each app's own interface, SwiftUI on iOS and Jetpack Compose on Android.
Decisions: [ADR 0023](../../docs/adr/0023-mobile-app-kmp.md) and
[ADR 0025](../../docs/adr/0025-native-interfaces.md). Work is planned in the Tracklet project
"Mobile app".

## Run it

Needs JDK 21, the Android SDK, Xcode and `xcodegen`. From the repository root, with Docker running:

```sh
just up && just seed            # development services and demo data (erases that database)
DEV_AUTH=1 BIND_ADDR=127.0.0.1:8098 PUBLIC_URL=http://127.0.0.1:8098 cargo run -p server
```

Debug builds offer that server at sign-in (`10.0.2.2:8098` from an Android emulator). Sign in as
`ada0@demo.test` with "Sign in without a code", or ask for a code and read it in the mail catcher
at <http://localhost:8025>. To try the mailed link against a local server, open its app form,
`tracklet://auth/<token>?code=<digits>`, built from the link in the mail (the simulator and
emulator only open `https` links of the associated server by themselves).

On a real iPhone the app offers the hosted server instead. To install it there (paired phone,
Developer Mode on, your Apple team id; the Release configuration compiles the shared Kotlin
optimised, and is still signed for development):

```sh
cd apps/mobile/iosApp && xcodegen generate -q
xcodebuild -project Tracklet.xcodeproj -scheme Tracklet -configuration Release \
  -destination 'platform=iOS,id=<udid>' -derivedDataPath ../build/ios-device -allowProvisioningUpdates \
  DEVELOPMENT_TEAM=<team> CODE_SIGN_STYLE=Automatic build
xcrun devicectl device install app --device <udid> ../build/ios-device/Build/Products/Release-iphoneos/Tracklet.app
```

```sh
just mobile-android             # build the debug APK
just mobile-ios                 # generate the Xcode project and build for the simulator
```

## Check it

```sh
just mobile-check               # everything below, on a Mac
just mobile-lint                # generated files, tokens, ktlint, detekt, module rules, Android lint
just mobile-ios-audit           # Apple's accessibility audit of the SwiftUI screens, on a simulator
just mobile-ios-measure         # start time and a long list, on an optimised build
just mobile-format              # ktlint, writing the files
just mobile-screenshots         # draw the screenshot tests' pictures anew
```

Shared tests run on the JVM (`testAndroidHostTest`) and on the iOS simulator
(`iosSimulatorArm64Test`); the database is tested against a real SQLite on the simulator.
Screenshot tests (`*ScreenshotTest`, with `core/testing`) draw each state of the Android screens
and compare it with the module's `screenshots/`. The SwiftUI screens have no picture tests: build
them (`just mobile-ios`) and look at them on a simulator. The `macos` workflow runs the
same.

`just mobile-ios-audit` walks the SwiftUI screens at the usual and the largest text size and runs
Apple's accessibility audit on each (`iosApp/UITests`). It needs the development server on :8098
with the demo data, whose sign-in without a code it uses. A finding fails it unless
`excuse(_:on:)` names why it is no fault of ours. With `TEST_RUNNER_SHOTS_DIR=<folder>` it also
writes a picture of each screen there.

## Dependencies

Gradle checks the sha256 of every file it downloads against `gradle/verification-metadata.xml`,
and fails on a file it does not know. After changing a dependency, a plugin or Gradle itself,
run `just mobile-verification` (macOS) and commit the file. A file only Linux downloads (CI names
it when it fails) is added by hand, its sha256 checked against the repository's own checksum.
Downloads go to Google's mirror of Maven Central first (`settings.gradle.kts`).

## Where things are

| Module | What it holds |
|---|---|
| `core/model` | plain types |
| `core/network` | Ktor client; the JSON types stay inside |
| `core/database` | Room over SQLite: what the phone keeps of one person's workspace, and the queue of changes |
| `core/data` | repositories: what screens ask |
| `core/presentation` | what both interfaces say and arrange: dates, list headings, property choices, text blocks, the editor's changes; for large screens, the desktop's keys (`commands`, a test keeps them as `crates/desktop/keymap.default.json` has them), the list's selection, the issue menu, the palette's search and the layout of a window by its width (`layout`, with `generated/LayoutTokens`) |
| `core/designsystem` | Android's tokens and components; `generated/` comes from the desktop sources; `Gallery()` shows them all |
| `core/testing` | screenshot helpers for Android's tests |
| `feature/auth`, `issues`, `compose`, `inbox`, `search`, `browse`, `settings` | a ViewModel in `commonMain`, its Android screens in `androidMain` |
| `shared` | wires the app together; builds the iOS framework (`iosMain/Bridge.kt` is what Swift asks); Android's tabs and switcher, and its frame by the window's width: the floating bar on a phone, a rail from 600 points, the desktop's sidebar from 1200 (`Bar.kt`, `Frame.kt`, `Sidebar.kt`); a list beside its issue on a tablet from 840, the inbox alone on a laptop (`Tabs.kt`, `Routes.kt`, rules in `core/presentation` `layout/Panes.kt`) |
| `androidApp` | Android's shell (`MainShell`): which frame, and the sheets |
| `iosApp` | the iOS app in SwiftUI (`project.yml` generates the project): `Shell` (tabs, switcher, messages), `Screens`, `Design`, `Core` |

## The SwiftUI app

- A screen owns its view models through a `ScreenOwner`, which ends them with it, and draws a
  state with `Observed`. It never keeps a copy of what the state says.
- A text field keeps its own words and takes the state's only when something else changed them:
  `.typed(_:kept:write:)`. Never bind a field straight to a state.
- Swift sees the shared types through SKIE. A sealed type is switched on with `onEnum(of:)`; an
  extension function of an enum is its method (`priority.label()`).
- `Shared` and SwiftUI both have a `Label`: write `SwiftUI.Label` and `IssueLabel`.
- What belongs to both apps goes to `core/presentation` or a view model, not into Swift.

## Data

Screens read only the database; the network writes into it (`core/data`).

- A list, a page, the directory and the inbox are asked for through `Fetches`: one request at a
  time for each, and nothing that was received a moment ago. The app opens on what it keeps,
  without a network.
- A change (a property, a comment, a reaction, a new issue, an inbox action) goes into the queue
  (`Outbox`) and shows at once, laid over the kept answers (`Overlay.kt`) and marked "Not sent".
  It is sent in order, under its own idempotency key; a refusal undoes it and says so.
- A change of the database's tables needs a Room migration: the schemas are in
  `core/database/schemas`. A change of a kept model only makes old copies read as absent.
- Each of the account's workspaces has its own database and queue. Unsent changes of all of them
  are sent, wherever the app is. Leaving a workspace removes its database.
- Signing out removes the databases; a session that expired leaves them, with their unsent
  changes, for the next sign-in.
- A read the server did not answer (502, 503, 504, no connection) is asked again twice. A write is
  repeated only by the queue.

## Lists

How a list is grouped, ordered and filtered is the server's work: the app sends the choice (kept on
the phone, per list) as the web app's `display` and `filter` parameters, and sorts the rows it gets
into the headings it gets (`issueSections`). Waiting changes are laid over the rows, which leave a
list they no longer belong to. A list asked again keeps what was read beyond its first page.

## Inbox

Reading, deleting, snoozing and "mark all as read" go through the same queue as every other change,
so they work without a network; deleting and snoozing offer "Undo". The server lists the snoozed
notifications too (`?snoozed=true`) and the phone hides them until asked or until their time has
come. "Mark all as read" says up to which notification (`through`), so what arrived unseen stays
unread. What is shown (read, snoozed, unread first, kinds) is kept for each workspace.

## Push notifications

The server sends them itself, straight to Apple and to Google (`crates/server/src/push`), and
offers only the platforms it holds a key for (`deploy/README.md`). The inbox offers to turn them on
once, and the settings do at any time, with the kinds to receive in each workspace. The phone
registers its token under its session (`PushRepository`), so signing out, there or from the list of
signed-in devices, ends delivery; what was already shown is cleared. Pressing a notification opens
its issue. With the app in front nothing is shown: the lists follow the server by themselves.

- **iOS** (`iosApp/Tracklet/Push.swift`): the entitlement says `development`; a store export
  changes it, and the app tells the server which of Apple's two services its token is for.
  A notification can be tried on a simulator with `xcrun simctl push`, its payload holding the
  page's address under `url`.
- **Android** (`androidApp/.../Push.kt`): needs the Firebase project's `google-services.json`, as
  `androidApp/google-services.json` (ignored by git) or at the path in `TRACKLET_FIREBASE`. A build
  without it has no push.

## Projects, views, teams and favorites

The switcher leads to favorites, projects, views and teams. A team's, a project's and a saved
view's issues are one list component (`feature/issues/list`), laid out and filtered like My
issues; a saved view brings its own filter and starting layout, and is not filtered again. A
project's page adds its overview and updates. All of it is kept like the rest and opens without a
network.

Favorites and the project pinned to the bar are `favorite` rows of the server, private to the
person, one per thing and workspace: the browser app shows the same favorites, and they change
through the queue, offline too. A pinned project takes the favorites' place in the bar; favorites
are then behind the switcher.

## Search

What the phone keeps answers at once. Issues are asked of the server when typing pauses, one
request at a time (more typing cancels the one under way), and not at all when another type is
chosen. Projects, views and teams are matched by name on the phone. While the field is empty it
lists what was opened lately, kept per workspace.

## Settings

Opened from the switcher's gear: account, workspace, push notifications, mail notifications (the
same record as the web's preferences, changed offline too), display (automatic, light or dark, kept on the phone),
signed-in devices (needs the server), the web app, the server's help and privacy pages, licences,
version and log out. The licences are every library of the build with its whole text, collected at
build time and read offline (`licences/README.md`).

## Sharing into a new issue

Text, links, pictures and PDFs shared from another app go into the draft of a new issue, which
opens; filing it works without a network like any other. On Android the app takes the share
itself and reads only what another app's provider hands over. On iOS the share extension
(`iosApp/ShareExtension`) writes it into the app group `group.app.tavren.tracklet` and says to
open Tracklet, which takes it up when it comes forward: an extension cannot open its app. A build
for a device needs that group on the developer account, which automatic signing registers
(`-allowProvisioningUpdates`).

## What texts show

Pictures of attached files are asked for with the session, which answers with a short-lived signed
address; the picture is then loaded without the session (Coil, memory only, nothing on disk).
Flowcharts are placed by the server, as for the web and desktop apps, and drawn by the app; a
diagram it cannot draw shows its source. Both are asked for once and keep working offline where
they were kept.

## Writing a new issue

The new issue sheet keeps what is written on the phone, files included, until it is filed or
discarded. Filing queues the issue and then its files, so it works without a network and creates
the issue once. Files come from the system's camera, photo and file screens (FileKit), go to a
signed address without the session, and are limited to what the server takes (25 MB).

## Editing texts

Descriptions and comments are typed as plain lines, each beginning with a mark of its kind
(`core/model/TextEditing.kt`). A line left as it was is saved as the very line it was, and a
changed line keeps the look, links and mentions of what was not retyped, so nothing the web or
desktop apps wrote is lost. A description is saved at once, against the version it was read at; if
someone else saved meanwhile, the writer keeps theirs or takes the other. What is typed is kept on
the phone until it is saved.

## Live updates

While the app is in front, it listens to the workspace's event stream (`core/data/Live.kt`). Each
change marks what it touches as old and fetches again what of that is on screen; the rest is asked
for when it is opened. The point of the server's log reached is kept with the data, so coming back
asks only for what was missed, and the server says when everything must be read again. While
changes are followed, kept answers do not age. Behind, the app starts nothing on the network. A
server that does not name rows (an older one) makes every reconnection a fresh read.

## The server's API

The app talks to `/api/web` (ADR 0024). `core/network` writes the JSON types by hand, and
`ContractTest` holds them to `apps/web/openapi.json`: every request of the app must be described,
every body accepted, and every field it reads promised. A change of the description that this
version could not follow fails the tests. `just api-compat <ref>` checks the other direction, for
apps already installed.

The app says what it is (`x-tracklet-client`). A server that no longer answers its version says
426, and the app shows that it must be updated, keeping what it has not sent.

## Sign-in and links

The app asks for the mail as `ios` or `android`; the server then mails six digits and a link to
`/auth/app#<token>&code=<digits>`. The keyboard offers the code (iOS reads it from Apple Mail),
and the link fills it in and signs in. A link that this phone did not ask for is confirmed first,
and no link changes the server. `/open#ENG-12`, `tracklet://issue/ENG-12` and the browser app's
address of an issue or a project (`/app/<workspace>/issue/…`, `…/project/…`) open that page, in
its workspace. A server that does not say `digit_codes` mails letters too, and gets a plain field.

A sign-in names the device and gets a session token, which the server lists under the device's
name and can end from elsewhere; a server that has no tokens yet gives the web app's cookie, which
the app uses the same way. The session and a code still waited for are kept in the iOS Keychain,
or encrypted with an Android Keystore key (`Vault`, implemented in each app module).

For mailed `https` links to open the apps, and for saved sign-ins to be offered, the server must
name them (`deploy/env.example`):

```sh
APPLE_APP_IDS=<team>.app.tavren.tracklet
ANDROID_APP_CERTS=app.tavren.tracklet=<SHA-256 of the signing certificate>
```

The apps name `tracklet.tavren.app` (`iosApp/project.yml`, `AndroidManifest.xml`). Associated
domains need a paid Apple developer team.

## Reopening where it was

Android brings tabs and their stacks back from the saved state. On iOS `Router` keeps the tab in
front and the pages open over each, for the visit they belong to, and forgets them on signing out.

## Icons and launch screens

`assets/icon.svg` is the one drawing. `gen_design.py` writes from it Android's logo, Android's
adaptive icon (foreground, background, monochrome) and splash icon, and iOS' Icon Composer icon
(`AppIcon.icon`) and launch screen assets.

## Rules

- A module depends only on what [the table in ADR 0023](../../docs/adr/0023-mobile-app-kmp.md),
  with the changes of [ADR 0025](../../docs/adr/0025-native-interfaces.md), allows; `./gradlew checkModuleRules` enforces it (`build-logic/.../ModuleRules.kt`).
- A feature never uses another feature, and never the transport.
- Screens take state and send events. Each ViewModel exposes one `StateFlow`; text fields keep
  their own words and take the screen's only when it changed them (`TypedText.kt` on Android,
  `Core/Typed.swift` on iOS).
- A change of what a screen shows is made in both interfaces.
- Colours, icons and the logo are generated for both: change `crates/ui/src/theme.rs`, `assets/icons` or
  `assets/icon.svg`, then run `python3 apps/mobile/scripts/gen_design.py`.
- iOS builds the layout from the system's parts,
  with their Liquid Glass. Android takes it in Material 3 Expressive: its buttons, connected
  button groups, split button, menus, loading indicator and springs, on solid surfaces in our
  colours. Only the bar at the foot is a floating one of our own. How things move is in the design
  system (`Transitions.kt`, `OnBack.kt`): whatever takes the way back follows the gesture.
  A screenshot holds the loading indicator still (`LocalInspectionMode`), as it never comes to
  rest on its own.

## What every change is held to

- **Screens**: each Android screen is a picture, and nothing pressable on it may be unnamed or
  smaller than 44 points (`core/testing/Accessibility.kt`). Main screens are also pictured at twice
  the text size. iOS screens are looked at on a simulator.
- **Contrast**: both themes' text colours against their grounds (`ContrastTest`).
- **Requests**: what walking through the app asks of the server (`RequestBudgetTest`).
- **Size**: the release APK stays under 10 MB (`:androidApp:checkReleaseSize`, in
  `just mobile-check`).
- **Journeys**: `just mobile-e2e http://127.0.0.1:8080` runs signing in, filing, commenting,
  finishing, the inbox, projects, devices and logging out against a running server with the
  development data and `DEV_AUTH=1`; The `macos` workflow does it when started by hand.

## Measuring

Debug builds are far slower than what people run. For Android, `./gradlew :androidApp:assembleBenchmark`
builds as a release does but talks to the development server of the machine; scroll it, then read
`adb shell dumpsys gfxinfo app.tavren.tracklet`. An emulator's graphics are simulated: compare
figures with each other, and judge smoothness on a phone.

On iOS `just mobile-ios-measure` times five starts of an optimised build and pages through the
Engineering team's list; the simulator must already be signed in to a large workspace (the same
rule: compare, do not judge).

Figures of 2026-11-28, native interfaces, 10,000-issue workspace (3,332 in the list):

| | iPhone 17 simulator, iOS 27 |
|---|---|
| Installed size, iPhone release build (unsigned) | 29 MB (11 MB zipped) |
| Start, average of 5 | 2.3 s |
| Memory on the list, before and after paging through it | 70 MB, 94 MB |

## Releasing

The version is in `version.xcconfig`; `just mobile-release` builds what is uploaded
([docs/mobile-release.md](../../docs/mobile-release.md)).

## Not there yet

Push notifications have not been sent to a real phone, which needs the Apple key and the Firebase
project (TRK-144, TRK-168). The first uploads to TestFlight and Play (TRK-171).
