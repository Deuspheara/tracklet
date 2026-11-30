# ADR 0026: a signed Mac app that updates itself

Status: accepted

## Context

The bundle of ADR 0018 is ad-hoc signed: it runs only on the Mac that built it, and every new
version means building again. Other people need a download macOS opens, and new versions without
commands. The code repository is private, so installed apps cannot read releases from it.

## Decision

- Releases are signed with a Developer ID (hardened runtime, no entitlements), notarized and
  stapled; the disk image too.
- Sparkle 2 updates the app. A pinned release, checked against its checksum
  (`scripts/fetch_sparkle.sh`), is embedded by `scripts/bundle.sh` and loaded while the app runs
  (`services::updater`), so ordinary builds need nothing and have no updates.
- Sparkle's own windows say what it found. The menu gains **Check for Updates…**.
- Every update is signed with an EdDSA key kept in the keychain; the app holds the public half
  and checks an archive before opening it.
- The feed and the files are static files on the Tracklet server under `/download/`, copied by
  `scripts/mac_release.sh publish`. The address is part of every installed copy.
- `CFBundleVersion`, which updates are compared by, is the time of the commit.
- A release build signs in to the hosted server unless told otherwise
  (`TRACKLET_DEFAULT_SERVER` at build time); other builds keep the development server.
- Releases are built on the owner's Mac, not by a workflow.

## Alternatives considered

GitHub releases in a second, public repository (no server change, but public); drawing the update
windows in the app (more code to keep, for windows seen rarely); an own update check (it would
have to replace a running app safely, which Sparkle already does); linking Sparkle at build time
(every build would need it).

## Consequences and limits

- Apple silicon only: the toolchain here builds no Intel code. The feed says so.
- The app now asks for macOS 12, the oldest this Sparkle runs on (it asked for 11).
- Losing both the update key and the Developer ID would strand installed copies.
- A server that is taken over could offer only updates signed with the key, and nothing older
  than what is installed; the feed itself is not signed.
