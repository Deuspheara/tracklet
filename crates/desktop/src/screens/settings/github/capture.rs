//! Capture-only server answers and open states of the GitHub page
//! (`--route settings-github [--state github-off|github-unconfigured|github-secret|github-menu|
//! github-disconnect|github-local|github-app|github-app-only|github-app-none|github-app-remove]`).
//! The `github-app*` states add the GitHub App: beside the webhook, alone, with nothing
//! connected, or asking to disconnect.
//!
//! Owns: `Tracklet::github_capture`. Entry points: called by `settings_capture`.
//! Not allowed: requests.
use super::super::*;
use crate::services::api_github::{GithubStatus, GithubTeam, GithubWebhook, RuleSlot, StateChoice};
use crate::services::api_github_app::{Connection, GithubApp, Health};

const URL: &str = "https://hooks.acme.test/webhooks/github/6f1c2b9a-58d4-4c43-9a0e-3b7f1d2e8c55";

impl Tracklet {
    /// Seed the connection and open what `state` names.
    pub(crate) fn github_capture(&mut self, state: Option<&str>) {
        let l = self.lookup.clone();
        let teams: Vec<GithubTeam> = l
            .teams
            .iter()
            .enumerate()
            .map(|(i, team)| {
                let states: Vec<StateChoice> = l
                    .states_by_team
                    .get(&team.id)
                    .into_iter()
                    .flatten()
                    .filter_map(|s| l.states.get(s))
                    .map(|s| StateChoice {
                        id: s.id,
                        name: s.name.clone(),
                        kind: s.kind,
                    })
                    .collect();
                let of = |kind| states.iter().find(|s| s.kind == kind).map(|s| s.id);
                let on = i == 0;
                let moves = [of(STATE_STARTED), of(STATE_STARTED), of(STATE_DONE)];
                GithubTeam {
                    id: team.id,
                    name: team.name.clone(),
                    key: team.key.clone(),
                    enabled: on,
                    moves: if on { moves } else { [None; 3] },
                    states,
                }
            })
            .collect();
        let first = teams.first().map(|t| t.id);
        let app_only = matches!(state, Some("github-app-only" | "github-app-none"));
        let connected = !app_only && !matches!(state, Some("github-off" | "github-unconfigured"));
        if state.is_some_and(|s| s.starts_with("github-app")) {
            self.github_app_capture(state, &teams);
        }
        let status = GithubStatus {
            configured: state != Some("github-unconfigured"),
            connected,
            webhook_url: connected.then(|| URL.to_string()),
            local_only: state == Some("github-local"),
            last_delivery: (state != Some("github-local")).then(|| {
                (
                    display_now_ms() - 3 * 60_000,
                    "pull_request: 1 linked, 1 moved".into(),
                )
            }),
            rejected_at: None,
            teams,
        };
        let seq = self.settings.github.status.begin();
        self.settings.github.status.finish(seq, Ok(vec![status]));
        match state {
            Some("github-secret") => {
                self.settings.dialog = Some(Dialog::GithubSecret(GithubWebhook {
                    url: URL.into(),
                    secret: format!("ghwh_{}", "3fa9c1d07b6e4a52".repeat(4)),
                }));
            }
            Some("github-menu") => {
                self.settings.menu = first.map(|t| Menu::GithubMove(t, RuleSlot::Merge));
            }
            Some("github-disconnect") => {
                self.settings.dialog = Some(Dialog::Confirm(Confirm::DisconnectGithub));
            }
            _ => {}
        }
    }

    /// Seed the GitHub App: three connections, or none.
    fn github_app_capture(&mut self, state: Option<&str>, teams: &[GithubTeam]) {
        let now = display_now_ms();
        let connection = |n: u128, account: &str| Connection {
            id: Uuid::from_u128(n),
            account: account.into(),
            revoked: false,
            health: Health::Healthy,
            synced_at: Some(now - 4 * 60_000),
            next_sync_at: Some(now + 2 * 3_600_000),
            changed_at: Some(now - 10 * 60_000),
            problem: None,
            repositories: ["app", "website", "infra"]
                .map(|r| format!("{account}/{r}"))
                .to_vec(),
        };
        let connections = if state == Some("github-app-none") {
            vec![]
        } else {
            vec![
                connection(801, "acme"),
                Connection {
                    health: Health::Failing,
                    problem: Some("the provider answered 502 Bad Gateway".into()),
                    ..connection(802, "acme-labs")
                },
                Connection {
                    revoked: true,
                    repositories: vec![],
                    ..connection(803, "old-org")
                },
            ]
        };
        self.settings.github.listed.insert(Uuid::from_u128(801));
        if state == Some("github-app-remove") {
            self.settings.dialog = Some(Dialog::Confirm(Confirm::DisconnectGithubApp {
                id: Uuid::from_u128(801),
                account: "acme".into(),
            }));
        }
        let app = GithubApp {
            configured: true,
            background: true,
            delayed_since: None,
            connections,
            teams: teams.to_vec(),
        };
        let seq = self.settings.github.app.begin();
        self.settings.github.app.finish(seq, Ok(vec![app]));
    }
}
