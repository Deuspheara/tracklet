//! The GitHub integration in the app with real clicks and keys: the settings page against a
//! stand-in server (connect, copy the secret, team rules, disconnect), and the links of an issue
//! (what shows, opening and copying them, whose activity it is).
use super::sidebar_click_tests::click;
use super::*;
use crate::data::SettingsPage;
use crate::screens::settings::Dialog;
use serde_json::{Value as J, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type App_ = gpui::Entity<Tracklet>;

const WS: Uuid = Uuid::from_u128(1);
const TEAM: Uuid = Uuid::from_u128(2);
const SECRET: &str = "ghwh_0123456789abcdef";
const HOOK: &str = "https://tracklet.test/webhooks/github/abc";

/// What the stand-in server holds, and the requests it saw (`METHOD path body`).
#[derive(Default)]
struct Server {
    connected: bool,
    enabled: bool,
    on_merge: Option<Uuid>,
    /// The GitHub App's connection, while there is one.
    app: Option<Uuid>,
    seen: Vec<String>,
}

impl Server {
    fn answer(&mut self, method: &str, path: &str, body: &str) -> J {
        let root = format!("/workspaces/{WS}/github");
        let tail = path.strip_prefix(&root).unwrap_or(path);
        match (method, tail) {
            ("GET", "") => {
                let done = Uuid::from_u128(103);
                json!({
                    "configured": true, "connected": self.connected,
                    "webhook_url": self.connected.then_some(HOOK), "local_only": false,
                    "last_delivery_at": null, "last_delivery": null, "rejected_at": null,
                    "teams": if self.connected { json!([{
                        "id": TEAM, "name": "Eng", "key": "ENG", "enabled": self.enabled,
                        "on_start": null, "on_review": null, "on_merge": self.on_merge,
                        "states": [{"id": done, "name": "Done", "kind": 3}],
                    }]) } else { json!([]) },
                })
            }
            ("POST", "" | "/secret") => {
                self.connected = true;
                json!({"webhook_url": HOOK, "secret": SECRET})
            }
            ("DELETE", "") => {
                self.connected = false;
                self.enabled = false;
                json!({"disconnected": true})
            }
            ("GET", p) if p.ends_with("/integrations/github") => {
                let connections: Vec<J> = self.app.iter().map(|id| json!({
                    "id": id, "account": "acme", "revoked": false, "health": "healthy",
                    "synced_at": 1, "next_sync_at": null, "changed_at": null, "problem": null,
                    "repositories": ["acme/app"],
                })).collect();
                json!({
                    "configured": self.app.is_some(), "background": true, "delayed_since": null,
                    "teams": if self.app.is_some() { json!([{
                        "id": TEAM, "name": "Eng", "key": "ENG", "enabled": self.enabled,
                        "on_start": null, "on_review": null, "on_merge": null, "states": [],
                    }]) } else { json!([]) },
                    "connections": connections,
                })
            }
            ("POST", p) if p.ends_with("/sync") => json!({"asked": true}),
            ("DELETE", p) if p.contains("/integrations/github/") => {
                self.app = None;
                json!({"disconnected": true})
            }
            ("PUT", _) => {
                let sent: J = serde_json::from_str(body).unwrap();
                if !self.enabled {
                    self.on_merge = Some(Uuid::from_u128(103));
                }
                self.enabled = sent["enabled"].as_bool().unwrap();
                if let Some(v) = sent.get("on_merge") {
                    self.on_merge = v.as_str().and_then(|s| s.parse().ok());
                }
                json!({})
            }
            _ => json!({}),
        }
    }
}

/// The stand-in server and what it holds.
fn stand_in() -> (String, Arc<Mutex<Server>>) {
    let server: Arc<Mutex<Server>> = Default::default();
    let url = super::stand_in::serve(server.clone(), |s, method, path, body| {
        s.seen.push(format!("{method} {path} {body}"));
        s.answer(method, path, body)
    });
    (url, server)
}

/// Run the window until `done` (answers come from real threads).
pub(super) fn wait(
    view: &App_,
    vcx: &mut VisualTestContext,
    what: &str,
    done: impl Fn(&Tracklet) -> bool,
) {
    for _ in 0..500 {
        vcx.run_until_parked();
        if view.read_with(vcx, |t, _| done(t)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never happened: {what}");
}

pub(super) fn clipboard(vcx: &mut VisualTestContext) -> String {
    vcx.read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default()
}

#[gpui::test]
fn github_is_set_up_and_removed_from_its_settings_page(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    // Tall enough for the whole page: clicks only reach what is on screen.
    vcx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(1800.)));
    let (url, server) = stand_in();
    view.update_in(vcx, |t, window, cx| {
        t.settings.remote_enabled = true;
        t.settings.github.api = Some(crate::api_client::ApiClient::new(url, "sess", WS));
        t.open_settings_page(SettingsPage::Github, window, cx);
    });
    wait(&view, vcx, "the status", |t| {
        t.settings.github.current().is_some_and(|s| !s.connected)
    });

    click(&view, vcx, "gh-connect");
    wait(&view, vcx, "the secret", |t| {
        matches!(t.settings.dialog, Some(Dialog::GithubSecret(_)))
            && t.settings.github.current().is_some_and(|s| s.connected)
    });
    click(&view, vcx, "gh-secret-copy");
    assert_eq!(clipboard(vcx), SECRET);
    click(&view, vcx, "gh-secret-url");
    assert_eq!(clipboard(vcx), HOOK);
    click(&view, vcx, "gh-secret-done");
    view.read_with(vcx, |t, _| assert!(t.settings.dialog.is_none()));
    click(&view, vcx, "gh-copy-url");
    assert_eq!(clipboard(vcx), HOOK);

    // Turn the team on: the server picks its statuses.
    click(&view, vcx, "gh-team-ENG");
    wait(&view, vcx, "the team's rule", |t| {
        let s = t.settings.github.current();
        s.is_some_and(|s| s.teams[0].enabled && s.teams[0].moves[2].is_some())
    });
    // The menu of "Merged": its first row leaves the status alone.
    click(&view, vcx, "gh-move-ENG-on_merge");
    view.read_with(vcx, |t, _| assert!(t.settings.menu.is_some()));
    vcx.simulate_keystrokes("home enter");
    wait(&view, vcx, "no move on merge", |t| {
        let s = t.settings.github.current();
        t.settings.menu.is_none() && s.is_some_and(|s| s.teams[0].moves[2].is_none())
    });
    wait(&view, vcx, "the server hearing of it", |_| {
        server.lock().unwrap().on_merge.is_none()
    });

    // A new secret asks first.
    click(&view, vcx, "gh-rotate");
    assert!(
        !server
            .lock()
            .unwrap()
            .seen
            .iter()
            .any(|r| r.contains("/secret"))
    );
    click(&view, vcx, "dlg-ok");
    wait(&view, vcx, "the new secret", |t| {
        matches!(t.settings.dialog, Some(Dialog::GithubSecret(_)))
    });
    vcx.simulate_keystrokes("escape");
    click(&view, vcx, "gh-secret-done");

    click(&view, vcx, "gh-disconnect");
    click(&view, vcx, "dlg-ok");
    wait(&view, vcx, "disconnected", |t| {
        t.settings.dialog.is_none() && t.settings.github.current().is_some_and(|s| !s.connected)
    });
    let seen = server.lock().unwrap().seen.clone();
    for wanted in [
        format!("POST /workspaces/{WS}/github "),
        format!("PUT /workspaces/{WS}/github/teams/{TEAM} {{\"enabled\":true}}"),
        format!("POST /workspaces/{WS}/github/secret "),
        format!("DELETE /workspaces/{WS}/github "),
    ] {
        assert!(seen.iter().any(|r| r == &wanted), "{wanted}: {seen:#?}");
    }
}

#[gpui::test]
fn the_github_app_is_looked_after_from_the_same_page(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    ui::force_probes();
    vcx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(1800.)));
    let (url, server) = stand_in();
    let connection = Uuid::from_u128(41);
    server.lock().unwrap().app = Some(connection);
    view.update_in(vcx, |t, window, cx| {
        t.settings.remote_enabled = true;
        t.settings.github.api = Some(crate::api_client::ApiClient::new(url, "sess", WS));
        t.open_settings_page(SettingsPage::Github, window, cx);
    });
    wait(&view, vcx, "the app", |t| {
        t.settings.github.current().is_some() && t.settings.github.current_app().is_some()
    });

    click(&view, vcx, "gh-app-repos-0");
    view.read_with(vcx, |t, _| {
        assert!(t.settings.github.listed.contains(&connection));
    });
    // Connecting happens in the web app, which GitHub sends the person back to.
    view.read_with(vcx, |t, _| {
        assert!(t.github_web_address().contains("/app"));
    });
    click(&view, vcx, "gh-app-sync-0");
    wait(&view, vcx, "the sync asked for", |t| {
        t.settings.github.pending.is_empty()
    });
    // The team rules are there without a webhook.
    click(&view, vcx, "gh-team-ENG");
    wait(&view, vcx, "the server hearing of it", |_| {
        server.lock().unwrap().enabled
    });

    click(&view, vcx, "gh-app-remove-0");
    click(&view, vcx, "dlg-ok");
    wait(&view, vcx, "disconnected", |t| {
        t.settings.dialog.is_none() && t.settings.github.current_app().is_none()
    });
    let seen = server.lock().unwrap().seen.clone();
    let root = format!("/workspaces/{WS}/integrations/github/{connection}");
    for wanted in [
        format!("POST {root}/sync "),
        format!("PUT /workspaces/{WS}/github/teams/{TEAM} {{\"enabled\":true}}"),
        format!("DELETE {root} "),
    ] {
        assert!(seen.iter().any(|r| r == &wanted), "{wanted}: {seen:#?}");
    }
}

fn insert<E: model::Entity>(view: &App_, vcx: &mut VisualTestContext, row: &E) {
    let op = protocol::Op::Insert {
        model: E::META.kind,
        id: row.id(),
        fields: row.to_fields(),
    };
    view.update(vcx, |t, cx| t.mutate(vec![op], cx));
}

fn link(issue: Uuid, kind: i64, number: i64, state: i64, url: &str) -> GitLink {
    let source = git_source_id(WS, "acme/app", kind, &number.to_string());
    GitLink {
        id: git_link_id(issue, source),
        team_id: TEAM,
        issue_id: issue,
        source_id: source,
        kind,
        repo: "acme/app".into(),
        number,
        reference: "ada/eng-1-login".into(),
        title: "Fix the login".into(),
        url: url.into(),
        state,
        closing: true,
        created_at: number,
        source_updated_at: number,
    }
}

#[gpui::test]
fn an_issue_shows_its_pull_requests_and_opens_only_github_addresses(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    ui::force_probes();
    let issue = fx.issues[0];
    let pr = "https://github.com/acme/app/pull/12";
    insert(&view, vcx, &link(issue, GIT_PULL_REQUEST, 12, GIT_OPEN, pr));
    // The branch the pull request comes from has no row of its own.
    let tree = "https://github.com/acme/app/tree/ada/eng-1-login";
    insert(&view, vcx, &link(issue, GIT_BRANCH, 0, GIT_OPEN, tree));
    let entry = IssueHistory {
        id: Uuid::from_u128(900),
        team_id: TEAM,
        issue_id: issue,
        actor_id: github_actor_id(WS),
        field: GIT_HISTORY_FIELD.into(),
        from_value: Some("linked".into()),
        to_value: Some("pull request acme/app#12".into()),
        created_at: 5,
    };
    insert(&view, vcx, &entry);
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));
    view.read_with(vcx, |t, _| {
        assert_eq!(t.lookup.user_name(entry.actor_id), "GitHub");
        assert!(
            !t.lookup.users.contains_key(&entry.actor_id),
            "in no picker"
        );
    });

    click(&view, vcx, "git-row-0");
    assert_eq!(vcx.opened_url().as_deref(), Some(pr));
    vcx.update(|_, cx| {
        assert!(ui::bounds_of(cx, "git-row-0").is_some());
        assert!(ui::bounds_of(cx, "git-row-1").is_none(), "one row");
    });
    click(&view, vcx, "git-copy-0");
    assert_eq!(clipboard(vcx), pr);
    assert_eq!(vcx.opened_url().as_deref(), Some(pr));

    // A row that points anywhere else (it could only come from a broken server) stays shut.
    view.update(vcx, |t, cx| {
        t.open_git_link("https://github.com.evil.test/x", cx);
        t.open_git_link("file:///etc/passwd", cx);
        assert_eq!(t.toasts.len(), 3, "copied, then two refusals");
    });
    assert_eq!(vcx.opened_url().as_deref(), Some(pr));
}

/// Whether `probe` is on screen.
fn shows(vcx: &mut VisualTestContext, probe: &str) -> bool {
    vcx.update(|_, cx| ui::bounds_of(cx, probe).is_some())
}

#[gpui::test]
fn the_branch_an_agent_works_on_shows_its_chip_from_the_links(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    ui::force_probes();
    let issue = fx.issues[0];
    let branch = "ada/eng-1-login";
    let row = IssueWorkspace {
        id: issue_workspace_id(issue, fx.me),
        team_id: TEAM,
        issue_id: issue,
        user_id: fx.me,
        branch: branch.into(),
        repo: String::new(),
        status: WORKSPACE_COMMITTED,
        created_at: 1,
        updated_at: 1,
    };
    insert(&view, vcx, &row);
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));

    // Nothing linked yet: what the agent said, and a click copies the name.
    click(&view, vcx, "branch-row-0");
    assert!(shows(vcx, "branch-chip-0-committed"));
    assert_eq!(clipboard(vcx), branch);
    assert_eq!(vcx.opened_url(), None);

    // GitHub saw the push: "Pushed", and the branch link has no row of its own.
    let tree = "https://github.com/acme/app/tree/ada/eng-1-login";
    insert(&view, vcx, &link(issue, GIT_BRANCH, 0, GIT_OPEN, tree));
    click(&view, vcx, "branch-row-0");
    assert!(shows(vcx, "branch-chip-0-pushed"));
    assert!(
        !shows(vcx, "git-row-0"),
        "the branch link is the branch row"
    );
    assert_eq!(vcx.opened_url().as_deref(), Some(tree));

    // Its pull request opens, then merges: the chip follows, and a click opens the pull request.
    let pr = "https://github.com/acme/app/pull/12";
    let pull = link(issue, GIT_PULL_REQUEST, 12, GIT_OPEN, pr);
    insert(&view, vcx, &pull);
    click(&view, vcx, "branch-row-0");
    assert!(shows(vcx, "branch-chip-0-pr_open"));
    assert!(shows(vcx, "git-row-0") && !shows(vcx, "git-row-1"));
    assert_eq!(vcx.opened_url().as_deref(), Some(pr));
    let merged = protocol::Op::Update {
        model: ModelKind::GitLink,
        id: pull.id,
        fields: [("state".to_string(), Value::Int(GIT_MERGED))].into(),
    };
    view.update(vcx, |t, cx| t.mutate(vec![merged], cx));
    vcx.run_until_parked();
    click(&view, vcx, "git-copy-0");
    assert!(shows(vcx, "branch-chip-0-merged"));

    // The copy button copies the name, without opening anything.
    click(&view, vcx, "branch-copy-0");
    assert_eq!(clipboard(vcx), branch);

    // Cleared when the worktree goes: the row leaves, and the pull request takes its place.
    let top = vcx.update(|_, cx| ui::bounds_of(cx, "branch-row-0").unwrap().origin.y);
    let gone = protocol::Op::Delete {
        model: ModelKind::IssueWorkspace,
        id: row.id,
    };
    view.update(vcx, |t, cx| t.mutate(vec![gone], cx));
    click(&view, vcx, "git-copy-0");
    let pull_top = vcx.update(|_, cx| ui::bounds_of(cx, "git-row-0").unwrap().origin.y);
    assert_eq!(pull_top, top);
}
