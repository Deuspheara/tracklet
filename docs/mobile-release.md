# Releasing the phone apps

CI builds the signed Android app, and sends it to Play internal testing and iOS to TestFlight once
set up ([releases](releases.md)). By hand:

`scripts/mobile_release.sh` builds what is uploaded and uploads nothing. Uploading, and everything
in the Apple and Google consoles, is done by the owner of the accounts.

## Each release

1. Set `MARKETING_VERSION` in `apps/mobile/version.xcconfig` when the version changes, and
   commit (`scripts/release.sh` does it). Both apps read it. The build number of what is uploaded
   is the time of the last commit, as CI's, so it grows by itself: commit before each upload.
   `TRACKLET_BUILD_NUMBER` replaces it. `CURRENT_PROJECT_VERSION` is only for development builds.
2. `just mobile-check`.
3. Android: `scripts/mobile_release.sh android`, then upload the `.aab` to the Play Console
   (internal testing first). The `.apk` beside it is the same build, to install by hand.
4. iOS: `scripts/mobile_release.sh ios`, then upload the `.ipa` with Transporter, or open the
   archive in Xcode and "Distribute App". It needs a release Xcode: App Store Connect refuses a
   build made by a beta (error 90534, after the upload), and the script stops before building
   with one. With a beta selected, name a release one for the build:
   `DEVELOPER_DIR=/Applications/Xcode-27.1.app/Contents/Developer scripts/mobile_release.sh ios`.
   When the Xcode changes, the script throws away what the previous one compiled.

Both are written to `apps/mobile/build/release/`.

A server that stops understanding an old app says so with `MIN_IOS_APP` / `MIN_ANDROID_APP`
(ADR 0024); raise them only for versions no longer installed from either store.

## Startup profile (Android)

The Android app ships a list of the code it runs at startup and while scrolling (a Baseline Profile),
so that Android compiles it ahead of time. It is kept in
`apps/mobile/androidApp/src/main/generated/baselineProfiles/`. Make it again after large changes to
the screens, with a device or emulator attached and a development server with its demo data:

```sh
cd apps/mobile
./gradlew :androidApp:generateBaselineProfile
./gradlew :baselineprofile:connectedBenchmarkReleaseAndroidTest   # startup and frame times
```

## Once, before the first release

Settings of the Mac that builds are in `~/.tracklet/release.env`: `DEVELOPMENT_TEAM=<team>`.

### Apple

- An app record in App Store Connect for `app.tavren.tracklet`.
- The identifiers `app.tavren.tracklet` and `app.tavren.tracklet.share`, with the app group
  `group.app.tavren.tracklet` and, for the app, associated domains and push notifications.
  Automatic signing (`-allowProvisioningUpdates`) registers them.
- For push, a key with "Apple Push Notifications service" (`deploy/README.md`).
- TestFlight: add yourself as an internal tester.

### Google

- An app in the Play Console for `app.tavren.tracklet`, with Play App Signing.
- An upload key, kept outside the repository, its password in the login keychain:

  ```sh
  keytool -genkeypair -v -keystore ~/.tracklet/upload.jks -alias upload \
    -keyalg RSA -keysize 4096 -validity 10000
  ```

  ```sh
  security add-generic-password -s tracklet-android-upload -a upload -w
  ```

  The release script finds both by those names. To keep them elsewhere, set `TRACKLET_KEYSTORE`,
  `TRACKLET_KEYSTORE_PASSWORD`, `TRACKLET_KEY_ALIAS` and `TRACKLET_KEY_PASSWORD`.
  **Back up** the file and its password in a password manager. With Play App Signing, Google can
  replace a lost upload key, which takes a request in the Play Console.
- For uploads from CI: a service account in a Google Cloud project, with a JSON key, invited in
  the Play Console (Users and permissions) with access to this app and the permission to release
  to testing tracks. Then `scripts/ci_secrets.sh play <key.json>` ([releases](releases.md),
  "Google Play"), and delete the key file.
- For push, a Firebase project with the Android app `app.tavren.tracklet`: put its
  `google-services.json` in `apps/mobile/androidApp/` (or name it in `TRACKLET_FIREBASE`) before
  building, and give the server its service account (`deploy/README.md`).

### The server

- `APPLE_APP_IDS=<team>.app.tavren.tracklet`
- `ANDROID_APP_CERTS=app.tavren.tracklet=<SHA-256>`: the fingerprint of the **app signing** key
  the Play Console shows (not the upload key), plus that of any build installed by hand.

## Privacy declarations

The apps talk to the server the person signs in to; they hold no analytics or advertising SDK.
Two outside services: push, where a notification passes through Apple or Google and an Android
build made with push holds Firebase Messaging, which registers the installation with Google; and
crash reports, which official builds send to Tracklet's own Sentry while "Send crash reports" is on
(below). iOS declares what is collected in `iosApp/Tracklet/PrivacyInfo.xcprivacy`. Answer both
stores the same way:

| Data | Collected | Linked to the person | Used for | Shared or tracking |
|---|---|---|---|---|
| Email address | yes | yes | signing in, account | no |
| Name | yes | yes | account | no |
| Photos and files attached | yes, when attached | yes | app function | no |
| Issues, comments and other content | yes | yes | app function | no |
| Device or other IDs (the push token) | yes, when notifications are on | yes | app function | no |
| Crash data (crash reports; Android freezes too) | yes, while "Send crash reports" is on | no | app function (Apple), analytics (Play) | no |

Play's data safety form also asks: data is sent encrypted (HTTPS); a person can delete their
account in the app or ask for it (see below). The camera is asked for only to take a photo to attach.

Export compliance: only the system's HTTPS (`ITSAppUsesNonExemptEncryption` is false).

## Crashes

Official builds report crashes and errors to Sentry, projects `tracklet-ios` and
`tracklet-android` (docs/sentry.md): the release workflow gives each build its DSN, release name
and environment; any other build has none, sends nothing and shows no switch. "Send crash reports"
in Settings is on by default and belongs to the phone. Android also reports freezes (ANRs); iOS
reports no hangs. Each report passes the shared filter, at most 10 of a kind and 60 in all an hour,
and 30 a day per phone. Apple's and Google's own crash pages (Xcode's Organizer, Android vitals)
keep working beside it.

The store answers for it:

- **App Store Connect**, App Privacy: Diagnostics, **Crash Data**: collected, not linked to the
  person, not used for tracking, for App Functionality. Nothing under Performance Data: hangs are
  not reported.
- **Play Console**, Data safety: App info and performance, **Crash logs** and **Diagnostics**
  (freezes): collected, not shared (Sentry processes them for us), not processed ephemerally,
  optional (the switch), for **Analytics**. Device or other IDs: no; the filter removes the
  SDK's installation id with the user.

## Review access

The server can accept one fixed code for one address that reaches one workspace of made-up data
(`deploy/README.md`, "Sign-in for store reviewers"). Set it up before submitting, then give the
stores, under App Review Information (App Store Connect) and App access (Play Console):

> Sign-in needs no password and no mailbox.
>
> 1. Open the app and leave the server address as it is.
> 2. Enter the email address: `<REVIEW_EMAIL>`
> 3. Ask for the code. No mail is sent for this address.
> 4. Enter the code: `<REVIEW_CODE>`
>
> The account holds made-up data only. Open "Welcome: start here" to try comments and changes.

Try those steps on a fresh install first. After the review, remove the three settings and restart
the server: the code stops working and the reviewers are signed out. Change the code between
reviews.

## Before a public (not test) release

- **Account deletion**: signing in with an address the server allows (`SIGNUP_ALLOWED`) makes an
  account, and both stores require a way to delete it from the app and (Play) a web page. The
  server deletes the signed-in person's account after a code mailed to their address
  (`/api/web/account/deletion`, TRK-172); the "Delete account" screens of the apps and the browser
  app use it. What they wrote stays under "Deleted user"; an only owner hands the workspace over
  first. A workspace whose only member they are goes with the account once they tick it on that
  screen (TRK-195); an older server that cannot do it keeps the account, and the screen says so.
  For the forms: deletion is in
  Settings, "Delete account", and the web page is `https://<server>/account-deletion`. Reviewers
  can try it with the review address: the review code also confirms deletion, and the address
  signs in again afterwards.
- **Review access**: reviewers need an account that signs in without reading a mailbox: see
  below.
- Store listing: the text, the answers and the screenshots are in `apps/mobile/store/`; the
  support, privacy policy and account deletion addresses are pages the server publishes once
  `SUPPORT_EMAIL` is set (`deploy/README.md`).
