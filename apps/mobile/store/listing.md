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

No advertising and no analytics. What you write goes to the server you sign in to.
```

## Age rating

No violence, adult content, gambling, advertising or purchases. People write to their own team's
workspace only: no public posting and no contact with strangers.

## Google Play, data safety

Answers that follow "Privacy declarations": data is collected (email, name, photos and files when
attached, other content, the push token) for app functionality and account management; none is
shared with third parties (Apple and Google deliver notifications on the server's behalf); all of
it is encrypted in transit; people can ask for deletion at the address above.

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
- `android-phone` (1200 × 2400: an emulator's 1080 × 2400 widened with the screen's own
  background, as Play takes no side more than twice the other).

To take the iOS ones again when the screens change, with a stable Xcode and the release server
built: `apps/mobile/store/capture.sh iphone-6.9 <simulator id>`, then the same with `ipad-13` on an
iPad 13" simulator, and `iphone-duo-outer` on an iPhone Duo one (iOS 27.1 runtime). It seeds its own `tracklet_store` database on :8098, drives the app with the
`StoreShots` UI test (the fifth picture with the server stopped), then runs `frame.py`; change
the captions in `frame.py` and run `python3 frame.py <device>` alone to frame again.
