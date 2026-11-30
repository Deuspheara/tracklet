<img src="assets/icon.svg" width="72" height="72" alt="">

# Tracklet

**The issue tracker for your team and its agents.** Fast and keyboard-friendly, on Mac, in the
browser and on your phone. It runs on a server you control.

![Tracklet on a Mac: the agent has created an issue and waits for approval before deleting another](website/static/img/agent-2360.webp)

<sub>The screen shows made-up data.</sub>

## What you get

- **Everything in one place.** Issues, boards, projects, cycles, documents and an inbox.
- **Quick to use.** Changes show at once, and almost everything has a keyboard shortcut.
- **Works offline.** On the Mac and phone apps, keep going without a connection; your work syncs
  when you are back.
- **A built-in agent that asks first.** It works with your rights. Deleting, archiving, or sending
  something outside Tracklet waits for your approval, and what it does is logged.
- **GitHub, connected.** Pull requests and commits show up on the issues they mention and move
  them along.
- **Your data stays with you.** One server, yours, with backups. People sign in with their email,
  no password.

## Where it runs

| | |
|---|---|
| **Mac** | A desktop app for Apple silicon, macOS 12 or later, that updates itself. |
| **Browser** | Nothing to install: open your server's address followed by `/app/`. |
| **iPhone and Android** | In testing; not in the app stores yet. |

## Agents

Connect the coding agent you already use: in the app, open **Settings**, then **Connect agents**.
Tracklet makes a key and shows what to paste. Any agent that supports MCP can read and plan your
work as a member of your team. It does not wait for approval the way the built-in agent does, so
use the read-only address for an agent that should only look.

## Run it for your team

You need a Linux server with Docker, a domain name and an email provider. A few commands set up
HTTPS, the database and backups. Follow the [hosting guide](deploy/README.md).

## License

Tracklet is free, open source software under the
[GNU Affero General Public License](LICENSE), version 3 or later, with an
[additional permission for app stores](APP-STORE-EXCEPTION.md). You may use, change and share it,
for any purpose. If you share a changed version, or let people use one over a network, you must
offer them its source under the same license. The license gives no right to the name Tracklet or
its logo.

Other people's work used here: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Reporting a
security problem: [SECURITY.md](SECURITY.md).

## For developers

- [Developing Tracklet](docs/DEVELOPMENT.md): run it on your machine, commands and shortcuts.
- [Contributing](CONTRIBUTING.md) and [architecture](docs/ARCHITECTURE.md).
- [Releases](docs/releases.md), and by hand: the [Mac app](docs/mac-release.md) and the
  [phone apps](docs/mobile-release.md).
