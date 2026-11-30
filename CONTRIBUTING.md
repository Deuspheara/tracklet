# Contributing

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
| `ci` | pushes to `main`, pull requests | secret scan, formatting and rules, then the jobs of what changed: server, desktop, web, browser tests, Android, dependencies. `ci-ok` sums them up |
| `macos` | by hand, or on phone changes when the repository variable `MACOS_CI` is `true` | iOS and phone screenshot tests; by hand also the journeys and accessibility audit |
| `weekly` | Mondays, by hand | dependency advisories, a long simulation |

Third-party actions are pinned to a commit and downloaded tools to a checksum
(`scripts/ci/install.sh`).
