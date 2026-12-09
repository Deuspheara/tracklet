# Third-party material

Parts of this repository are other people's work, under their own licenses, which stay in force.

| What | Where | License |
|---|---|---|
| [Lucide](https://lucide.dev) icons, some from Feather | `assets/icons/lucide`, and copies made for the web and phone apps | ISC and MIT: `assets/icons/lucide/LICENSE` |
| [Phosphor Icons](https://phosphoricons.com) | `assets/icons/avatars` (the `ph-*` project symbols), and copies for the web and phone apps | MIT: `assets/icons/avatars/LICENSE` |
| Inter typeface | `assets/fonts`, `website/static/fonts` | SIL Open Font License 1.1: `assets/fonts/Inter-OFL.txt` |
| IBM Plex typefaces | `assets/fonts` | SIL Open Font License 1.1: `assets/fonts/IBMPlexSans-OFL.txt`, `IBMPlexMono-OFL.txt` |
| gpui-base | a dependency, its license shipped with the Mac app | Apache-2.0: `packaging/licenses` |
| [Sparkle](https://sparkle-project.org) | downloaded when the Mac release is built, shipped in it | MIT, copied into the app |

Libraries are listed in `Cargo.lock`, `apps/web/bun.lock` and `apps/mobile/gradle`. Their
licenses are checked by `cargo deny` (`deny.toml`); the Mac app carries the Rust ones
(`Contents/Resources/licenses`), and the phone apps show theirs in Settings.
