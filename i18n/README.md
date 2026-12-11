# Translations

`en/` is the reference; every other language has the same files and keys.

- Flat keys, named after the screen: `auth.email.title`.
- Placeholders: `{name}`. A translation uses the same ones as English.
- Plurals: an object with CLDR categories (`one`, `other`, ...) chosen by `{count}`:
  `{"one": "{count} issue", "other": "{count} issues"}`.

Files named `mac-<area>.json` hold words only the Mac app says; the web app leaves them out.
Files named `phone-<area>.json` hold words only the phone apps say: `phone-shared.json` becomes a
Kotlin table (what the code both apps share says), each other one becomes the Android
string resources of `feature/<area>` and joins the iOS strings files. The phone screens' list of shared keys is in `apps/web/scripts/i18n_phone.ts`.

The Mac app also reads `auth.json`; to share another file with it, name it in `apps/web/scripts/i18n.ts`.
Files named `server-<area>.json` hold the server's mails, written in the language of the request
that caused them (`Accept-Language`).

After a change, run `bun run i18n` in `apps/web`; it writes the files the apps read, which are
committed. `bun run check` fails when they are out of date, or a language misses a key.

The apps follow the device's language and fall back to English.

To add a language, copy `en/` to a folder named by its code, translate, and run the generator.

## French words

Use the same ones on every platform:

| English | French |
|---|---|
| issue | ticket |
| workspace | espace de travail |
| team | équipe |
| project | projet |
| view | vue |
| label | étiquette |
| inbox | boîte de réception |
| draft | brouillon |
| settings | réglages |
| sign in / sign out | se connecter / se déconnecter |

Speak to the reader with "vous". "Agent", "cycle", "initiative" and "triage" stay as they are.
