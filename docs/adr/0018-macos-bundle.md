# ADR 0018: macOS app bundle, `tracklet://` links and system notifications

Status: accepted

## Context

The desktop app shipped as a bare binary. macOS only gives a URL scheme to an app bundle,
`UNUserNotificationCenter` aborts a process without a bundle identifier, and the `osascript` banners
used so far are attributed to Script Editor and cannot call back into the app. An app started from
Finder also has none of the `TRACKLET_*` variables the binary is configured with.

## Decision

- `scripts/bundle.sh` (`just bundle`, `just install-app`) assembles `Tracklet.app`: the release
  binary, `packaging/macos/Info.plist` (`dev.tracklet.desktop`, `CFBundleURLTypes` for `tracklet`),
  our icon (`icon.svg` to the committed `Tracklet.icns`) and an ad-hoc `codesign`. The script never
  launches or registers the app.
- Configuration without a shell: the bundled app exports `launch.json` from the config directory
  as the matching variables before any thread starts; a set variable wins. Without a configured
  server it uses the saved session's server. The plain binary reads only its environment.
- Links arrive through gpui's `Application::on_open_urls`, registered before `run` so that the URL
  that launched the app is kept. They queue until the app is ready, then wait for the target to be
  in the local data (given up 3 s after the client is current, or after 60 s offline).
- Links are untrusted: strict parsing (length, exact segments, per-kind alphabets), navigation only,
  and an invitation always asks, with Cancel as the default button. A link never switches
  workspaces, and a draft in the create dialog is not navigated away from.
- Notifications use gpui's system notification API (`UNUserNotificationCenter`) only when the
  executable sits in `*.app/Contents/MacOS`; otherwise `osascript`, without click handling. The
  existing preferences decide what fires; the permission prompt appears with the first banner. The
  target travels in the notification identifier, so a click also works after a restart.
  Notification rows name no comment: the click picks the actor's newest comment on the issue (for a
  mention, one that mentions the reader), unfolds its thread and scrolls to the end of the activity
  when that thread is the last one.

## Alternatives considered

Own `objc2-user-notifications` delegate (gpui already has one, with the same bundle guard);
`cargo-bundle` (one more pinned tool for a few files); `LSEnvironment` in `Info.plist` (changing it
breaks the signature).

## Consequences and limits

- Ad-hoc signed, not notarized: for the machine that built it; a rebuilt app may be asked for the
  notification permission again.
- A denied permission silently drops banners (no fallback to `osascript` from the bundle).
- Scrolling to an older comment thread needs per-comment bounds from the issue detail screen.
- Verified by unit and headless tests, `plutil` and `codesign --verify` only. Launching, Launch
  Services registration, real URL delivery and real notifications have not been exercised.
