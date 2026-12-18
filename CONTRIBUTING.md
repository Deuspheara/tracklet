# Contributing

## License of what you send

Tracklet is under the [GNU Affero General Public License](LICENSE), version 3 or later, with an
[additional permission for app stores](APP-STORE-EXCEPTION.md). **By submitting a contribution
you agree** that:

- it is your own work, or you have the right to submit it, and you say so where parts are not;
- it is licensed to everyone under those same terms, the additional permission included.

You keep the copyright in your work. For anything large, open an issue first.

Behaviour: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Security problems: [SECURITY.md](SECURITY.md),
not a public issue.

## Set up

`docs/DEVELOPMENT.md` lists the prerequisites. Then `just hooks` turns on the commit checks; they need
[gitleaks](https://github.com/gitleaks/gitleaks) (`brew install gitleaks`).

## Commits and pull requests
- [Conventional Commits](https://www.conventionalcommits.org): `type(scope): what changed`, 72
  characters at most. Types: `feat fix perf refactor docs test build ci chore style revert`.
- Work on a branch and open a pull request. It is squashed into one commit on `main`, so its title
  follows the same format.
- Never commit secrets, signing keys or `.env` files. Keep files under 1 MB.

## Checks
Locally: `just lint`, `cargo test --workspace` (after `just up`), `just web-check`,
`just mobile-check`.

| Workflow | When | What |
|---|---|---|
| `ci` | pushes to `main`, pull requests | secret scan, formatting and rules, then the jobs of what changed: server, desktop, web, browser tests, Android (tests and screen pictures included), dependencies. `ci-ok` sums them up |
| `macos` | by hand, or on phone changes when the repository variable `MACOS_CI` is `true` | iOS tests and app build; by hand also the journeys and accessibility audit |
| `weekly` | Mondays, by hand | dependency advisories, a long simulation |
| `release` | `v*` tags; signing after approval | all of `ci`, then signed builds on a GitHub release ([docs/releases.md](docs/releases.md)) |
| `feed` | after a release, by hand | the Mac update feed |

Third-party actions are pinned to a commit and downloaded tools to a checksum
(`scripts/ci/install.sh`).
