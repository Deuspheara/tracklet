# Releasing the Mac app

Releases of the hosted app are built by CI ([releases](releases.md)). This page is what that job
does, and how to do it from a Mac: for a server of your own, or to try a build.

People download `https://tracklet.tavren.app/download/Tracklet.dmg`; installed copies find newer
releases by themselves. The app is signed with the team's Developer ID, notarized by Apple and
updated with [Sparkle](https://sparkle-project.org) (ADR 0026). Releases are built on a Mac with
the keys, and copied to the server. For Apple silicon only, macOS 12 or
later.

## Each release

1. Raise `version` under `[workspace.package]` in `Cargo.toml` when people should see a new one,
   and commit. Updates are compared by a build number, the time of the commit, so every release
   is a later commit than the one before.
2. `scripts/mac_release.sh build`: builds against the hosted server, signs, notarizes, and
   writes the disk image, the update and `appcast.xml` into `target/mac-release/`.
3. `scripts/mac_release.sh publish <ssh destination> [ssh options...]`: copies them to the
   server, the feed last, and reads the feed back.

Installed copies ask once a day, and when someone chooses **Check for Updates…** in the Tracklet
menu. A release cannot be taken back from copies that installed it: to undo one, release the
older code as a new commit.

The release workflow splits this in two machines: `mac_release.sh compile` where no key is, then
`TRACKLET_PREBUILT=1 mac_release.sh build` where the keys are ([releases](releases.md)). By hand,
`build` alone does both on this Mac.

`build --unnotarized` makes the same files without Apple's notary, from uncommitted code if
need be, to try a build. `publish` refuses them.

`build` also leaves `target/mac-release-symbols/tracklet.dSYM`, the debug information of the
binary it shipped (checked to be the same build), for crash reports (ADR 0034). It is not
published: the release workflow uploads it to Sentry. A build made by hand reports crashes only
when `TRACKLET_SENTRY_DSN` is set while it builds; then upload its dSYM too
(`scripts/sentry_release.sh symbols desktop target/mac-release-symbols/tracklet.dSYM`).

## Settings

In the environment, or in `~/.tracklet/release.env`:

```sh
TRACKLET_SIGN_IDENTITY="Developer ID Application: <name> (<team>)"
TRACKLET_TEAM_ID=<team>
TRACKLET_NOTARY_PROFILE=tracklet-notary
```

## Once

- **Developer ID certificate**: a "Developer ID Application" certificate with its private key in
  the login keychain (`security find-identity -v -p codesigning`).
- **Notary access**, kept in the keychain under the profile named above. With an App Store
  Connect API key (Users and Access, Integrations, App Store Connect API; the page shows the key
  and issuer ids, and the `.p8` file downloads once):

  ```sh
  xcrun notarytool store-credentials tracklet-notary --key <AuthKey_ID.p8> --key-id <ID> --issuer <issuer id>
  ```

- **Update key**: an EdDSA key in the login keychain, account `tracklet`; its public half is
  `SUPublicEDKey` in `packaging/macos/Info.plist`. After `scripts/fetch_sparkle.sh`:

  ```sh
  packaging/macos/vendor/sparkle-bin/generate_keys --account tracklet
  ```

  **Back it up.** Export it, keep the file in a password manager, then delete the file:

  ```sh
  packaging/macos/vendor/sparkle-bin/generate_keys --account tracklet -x tracklet-update.key
  ```

  On another Mac, `-f tracklet-update.key` puts it back. Installed apps accept only updates
  signed with this key (or, to change keys, signed by the same Developer ID).
- **The server** serves `/download/` once `DOWNLOAD_DIR` is set (`deploy/README.md`, "The Mac
  app").

## Trying an update

Build with another feed and a lower number, ad-hoc signed or not:

```sh
TRACKLET_SPARKLE=1 TRACKLET_BUILD_NUMBER=1 TRACKLET_FEED_URL=<address of a test feed> scripts/bundle.sh
```

`Tracklet.app/Contents/MacOS/tracklet --updater-check` says whether a bundle's updater starts,
without opening a window.

## What a person who used a development build sees

The signature changes, so macOS asks once whether the app may read its saved sign-in from the
keychain, and may ask again for notifications.
