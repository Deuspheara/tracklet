# Releases

CI builds, signs and publishes releases (`.github/workflows/release.yml`). Nothing in it reaches
the server: the server and the browser app are deployed by hand (`deploy/README.md`).

## Release

```sh
scripts/release.sh 0.2.0-beta.1    # a beta
```

```sh
scripts/release.sh 0.2.0           # a release
```

It sets the version, commits, tags `v<version>` and pushes. Then approve the run on GitHub
(Actions, `release`, "Review deployments"). It asks again as the signing jobs come up: once for
the builds, then for the Mac and Android signing jobs, which start after their builds. The run
does not repeat CI: it checks that main's `ci` passed on the commit before the tag and that the
tag changes only the version (it waits for that `ci` when it is still running), then:

| Platform | What it publishes on the GitHub release |
|---|---|
| Mac | A notarized disk image, the update and its signed feed entry |
| Android | A signed APK, to install by hand. The bundle for Google Play stays with the run for seven days, and goes to Play internal testing once set up ("Google Play" below) |
| iOS | A build in TestFlight, once set up ("iOS" below) |

Release from a main whose last commit passed `ci`: a release made right after a merge waits up
to 40 minutes for it, and fails if it failed.

The Mac app is compiled in `mac-compile`, a job that names no signing key, since the compile
runs the build code of every dependency. `mac` signs and notarizes that binary without compiling
or running it, and `mac-check` starts the signed app on a runner without keys. Never move a
compile or a run of the app into `mac`.

Android is the same: `android-compile` builds the bundle and the APK unsigned, and names no
upload key. `android` signs those files with `jarsigner` and `apksigner`. Never run Gradle in
`android`.

The iOS job is not split: Xcode signs while it archives, with the App Store Connect key.

If a job fails for a reason outside the code (GitHub has no free Mac runner, Apple's notary does
not answer), use "Re-run failed jobs". Otherwise fix `main` and release the next number.

## How the Mac app updates

Installed apps read the address in `SUFeedURL` (`packaging/macos/Info.plist`),
`https://tracklet.tavren.app/download/appcast.xml`, which the server sends on to the feed CI
keeps: the `appcast.xml` of the release named `appcast`. `feed.yml` rebuilds it from the
releases after each one; run it by hand after editing or deleting a release.

- A beta is an entry on the feed's `beta` channel. It is offered to apps that follow betas:
  those that are betas themselves, and those where **Preferences, Beta updates** is on.
- A release is offered to everyone, beta followers included.
- Apps compare the build number, which is the time of the release's commit.
- An installed release cannot be taken back: publish a newer one.

### Once, on the server

In `deploy/.env`, then `./ctl.sh upgrade`, point the server at the feed and the download of your
own GitHub releases (replace `<owner>/<repo>` with yours):

```sh
MAC_FEED_URL=https://github.com/<owner>/<repo>/releases/download/appcast/appcast.xml
```

Set it after the first run of `feed.yml`. After the first release that is not a beta, send the
download button there too:

```sh
MAC_DOWNLOAD_URL=https://github.com/<owner>/<repo>/releases/latest/download/Tracklet.dmg
```

## Once: the keys

`scripts/ci_secrets.sh` stores them in the `release` environment. Run it yourself, on the Mac
that holds them.

```sh
scripts/ci_secrets.sh first
```

It sets up the environment, then sends the Mac keys and the Android key. It asks for the
notary's issuer id (App Store Connect, Users and Access, Integrations), and macOS asks before
each key leaves the keychain: allow it. The certificate is the one `TRACKLET_SIGN_IDENTITY`
names ([Mac release](mac-release.md), "Settings"). To export it yourself instead, give the
`.p12` to `scripts/ci_secrets.sh mac <file>`, then run `scripts/ci_secrets.sh android`.

| Secret | What it is |
|---|---|
| `MACOS_CERT_P12`, `MACOS_CERT_PASSWORD`, `MACOS_SIGN_IDENTITY` | The Developer ID certificate |
| `NOTARY_KEY_P8`, `NOTARY_KEY_ID`, `NOTARY_ISSUER_ID` | The notary's App Store Connect key |
| `SPARKLE_PRIVATE_KEY` | Signs updates: installed apps accept no other key |
| `ANDROID_KEYSTORE`, `ANDROID_KEYSTORE_PASSWORD` | The upload key |
| `ANDROID_GOOGLE_SERVICES` | Optional: push notifications |
| `SENTRY_AUTH_TOKEN` | Optional: records each release in Sentry and uploads the Mac app's debug information ([Sentry](sentry.md)); needed once `SENTRY_DSN_DESKTOP` is set |
| `SENTRY_DSN_DESKTOP`, `SENTRY_DSN_IOS`, `SENTRY_DSN_ANDROID` | Optional: where the official apps report errors |
| `PLAY_SERVICE_ACCOUNT_JSON` | Optional: uploads to Play internal testing |
| `APPSTORE_KEY_P8`, `APPSTORE_KEY_ID`, `APPSTORE_ISSUER_ID` | Optional: uploads to TestFlight |

The Sentry values are stored with `scripts/ci_secrets.sh sentry`. Without them a release is
built and published all the same. One exception: with `SENTRY_DSN_DESKTOP` set, the Mac app
reports crashes, and the `mac` job fails when its debug information cannot be uploaded (no
token, or Sentry refuses it), since those reports could not be read.

Files are stored as base64. The team that must have signed is `TRACKLET_TEAM_ID` in
`release.yml`.

### iOS

Create the app record in App Store Connect ([mobile release](mobile-release.md)) and an API key
whose role may create distribution certificates in the cloud (Admin does) and upload builds.
Then `scripts/ci_secrets.sh ios <AuthKey_ID.p8>`, which also turns the iOS job on.

### Google Play

Create the app in the Play Console and upload its first bundle by hand
([mobile release](mobile-release.md)): Play takes uploads from CI only for an app it knows. Then
give CI a service account that may release to testing tracks, and
`scripts/ci_secrets.sh play <key.json>`, which also turns the upload on (repository variable
`RELEASE_PLAY`). Each release then sends its bundle to internal testing.

While the app has never been published, Play takes a release only as a draft: set the repository
variable `PLAY_RELEASE_STATUS` to `draft` (the script says how), roll each one out in the Play
Console, and remove the variable once the app is published.
