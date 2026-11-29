# Licences shipped with the apps

Both apps show, offline, every library they are built with and its full licence (Settings,
"Licences"). The list is made at build time (`build-logic/src/main/kotlin/Licences.kt`) from the
dependencies of each build, so a new one appears by itself.

The licence a library declares in its Maven description chooses its text:

- Apache 2.0: `Apache-2.0.txt`.
- The Android SDK licence (Google's own libraries): `Android-SDK.txt`; the notices inside their
  archives are listed too.
- Any other names its copyright holder in its text, so the text is the library's own:
  `groups/<group>.txt`, or `groups/<group>.<artifact>.txt`. **The build fails until it is there**:
  copy it from the library's repository or archive.

`bundled.tsv` lists what ships without being a dependency (icons, code inside another library).
Add a line when something of that kind is copied in.
