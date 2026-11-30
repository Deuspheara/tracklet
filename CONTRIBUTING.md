# Contributing

## License of what you send

Tracklet is source available under the [Business Source License](LICENSE) and also sold under
commercial licenses ([COMMERCIAL.md](COMMERCIAL.md)). So that this stays possible, **by
submitting a contribution you agree** that:

- it is your own work, or you have the right to submit it, and you say so where parts are not;
- you give Quentin Gaillardet a perpetual, worldwide, irrevocable, royalty-free right to use,
  copy, modify, distribute and license it under any terms, commercial ones included, with the
  patent rights needed for that;
- it is published here under the license of this repository.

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
| `ci` | pushes to `main`, pull requests | secret scan, formatting and rules, then the jobs of what changed: server, desktop, web, browser tests, Android, dependencies. `ci-ok` sums them up |
| `macos` | by hand, or on phone changes when the repository variable `MACOS_CI` is `true` | iOS and phone screenshot tests; by hand also the journeys and accessibility audit |
| `weekly` | Mondays, by hand | dependency advisories, a long simulation |

Third-party actions are pinned to a commit and downloaded tools to a checksum
(`scripts/ci/install.sh`).
