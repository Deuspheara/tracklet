# Store listing

What to paste into App Store Connect and the Play Console. Lengths are the stores' limits. Check
the name is free on both stores before the first upload. Privacy answers are in
`docs/mobile-release.md`, "Privacy declarations"; screenshots are in `screenshots/`.

## Both stores

- **Name** (30): `Tracklet`
- **Category**: Productivity
- **Price**: free
- **Support address**: `https://<server>/support`
- **Privacy policy**: `https://<server>/privacy`
- **Account deletion** (Play, "Data deletion"): `https://<server>/account-deletion`

The three pages are published by the server once `SUPPORT_EMAIL` is set (`deploy/README.md`).

## App Store

**Subtitle** (30)

```text
Plan and track your work
```

**Promotional text** (170)

```text
Your team's issues and inbox on your phone. Read and write without a network: changes are sent when you are back.
```

**Keywords** (100, commas, no spaces)

```text
issues,issue tracker,projects,tasks,team,bugs,planning,inbox,offline,self-hosted,workflow
```

**Description** (4000): the text under "Description" below.

## Google Play

**Short description** (80)

```text
Your team's issues and inbox, also without a network. Needs a Tracklet server.
```

**Full description** (4000): the text under "Description" below.

## Description

```text
Tracklet is where your team plans its work. This app puts your issues, projects and inbox on your phone.

You need an account on a Tracklet server: sign in with your email address and the code mailed to it, or point the app at your own server on the sign-in screen.

WHAT NEEDS YOU
• An inbox of assignments, mentions, comments and status changes. Mark read, snooze or delete, or mark everything read at once.
• My issues: what is assigned to you, what you created and what you follow.
• Notifications on your phone, with the kinds you choose, when your server sends them.

WORK ON IT
• Change status, priority, assignee, labels, project, cycle, estimate and due date.
• Read and write descriptions and comments, react, and attach photos and files.
• File a new issue in a few taps, or share a link, a picture or a PDF into one from another app.

FIND IT
• Search issues, projects, views and teams.
• Browse projects, saved views and teams; star what you return to.
• Group, order and filter any list.

WITHOUT A NETWORK
• What you have opened stays readable.
• Changes you make wait and are sent in order when you are back online.

No advertising and no tracking. You can delete your account from the app's settings.
```

## Age rating

No violence, adult content, gambling, advertising or purchases. People write to their own team's
workspace only: no public posting and no contact with strangers.

## Google Play, data safety

Follows "Privacy declarations" and "Crashes" in `docs/mobile-release.md`, field by field:

- Data is collected; all of it is encrypted in transit (HTTPS). Accounts are made by signing in
  with an email address and a mailed code; people delete theirs in the app (Settings, "Delete
  account") or at `https://<server>/account-deletion`, and can ask for other data to go by
  writing to the support address.
- Personal info, **Name** and **Email address**: required, for app functionality and account
  management.
- **Photos**, **Videos** and **Files and docs**: optional (only what people attach), for app
  functionality.
- App activity, **Other user-generated content** (issues, comments, reactions): required, for app
  functionality.
- **Device or other IDs** (the push token; Firebase Messaging registers the installation):
  optional (notifications), for app functionality.
- App info and performance, **Crash logs** and **Diagnostics** (freezes): optional ("Send crash
  reports"), for analytics.
- None of it is shared: Apple and Google deliver notifications and Sentry processes crash
  reports on our behalf, which Play does not count as sharing. Nothing is processed ephemerally.

## Screenshots

In `screenshots/`, from made-up data (`seed_store.py`: invented people on `exemple.test`). Upload
them in the order of their numbers.

- `iphone-6.9` (1320 × 2868) and `ipad-13` (2064 × 2752, needed because the app runs on iPad): the
  framed pictures, a French caption (an accent label, then the sentence in bold) over the screen,
  large and running off the bottom edge, on a soft pastel gradient. The raw
  captures they come from are in `screenshots/raw/`. App Store Connect's iPhone slot refuses
  1320 × 2868 and takes 1206 × 2622: upload `iphone-6.3`, the same pictures at that size, which
  `frame.py` writes with the 6.9" ones.
- `iphone-duo-outer` (1398 × 2034): the iPhone Duo folded, its outer display, from a simulator
  of the iPhone Duo on iOS 27.1 (the app shows its controls in the side bar there). The inner
  display (2007 × 2853) needs the phone unfolded, which the simulator tools cannot do without
  the Simulator app; it has no pictures yet.
- `android-phone` (1080 × 1920, 9:16, which Play may promote): the same five screens and captions,
  framed the same way, from the emulator `Phone_Pixel8_API36` (1080 × 2400) in light appearance.
- `android-tablet-7` (1600 × 2560, portrait: the rail), `android-tablet-10` (2560 × 1600, landscape:
  the side bar, the list and the issue side by side) and `android-laptop` (1920 × 1080, the exact
  16:9 of Play's "Chromebook" slot): the same five screens and captions, from an emulator of the
  `medium_tablet` profile (turned for the 7" one) and one of the `desktop_large` profile.
- `play/`: Play's other two pictures, `icon.png` (512 × 512, the logo full bleed: Play rounds it) and
  `feature-graphic.png` (1024 × 500), written by `play.py` from `assets/icon.svg` and the first
  Android picture.

To take the iOS ones again when the screens change, with a stable Xcode and the release server
built: `apps/mobile/store/capture.sh iphone-6.9 <simulator id>`, then the same with `ipad-13` on an
iPad 13" simulator, and `iphone-duo-outer` on an iPhone Duo one (iOS 27.1 runtime). It seeds its own `tracklet_store` database on :8098, drives the app with the
`StoreShots` UI test (the fifth picture with the server stopped), then runs `frame.py`; change
the captions in `frame.py` and run `python3 frame.py <device>` alone to frame again.

The Android ones, with an emulator booted and the server built (`cargo build -p server`):
`apps/mobile/store/capture_android.sh <adb serial>`; it seeds its own `tracklet_store_android`
database, signs in, drives the app with `adb` (the fifth picture with the server stopped) and runs
`frame.py android-phone`. Then `python3 play.py` for the icon and the feature graphic. Its header
lists the settings for a busy machine (`PORT`, `APK`, `BUILD_SLOT`). `DEVICE=android-tablet-7`,
`android-tablet-10` or `android-laptop` takes the large-screen ones on the matching emulator.
