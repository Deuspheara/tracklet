//! The workspace the agent tests start from, against a stand-in GitHub.
use crate::ai::Rig;
use crate::support::{server, text};

use connectors::fake::{FakeGitHub, Pull};
use reqwest::Method;
use serde_json::json;
use server::config::Config;
use sqlx::PgPool;
use uuid::Uuid;

const REPO: &str = "acme/app";

/// A workspace connected to a repository with `n` open pull requests, and `n` issues.
pub(crate) async fn rig(pool: PgPool, n: i64) -> Rig {
    rig_with(pool, n, |_| {}).await
}

/// The same, on a server set up further by `tweak`.
pub(crate) async fn rig_with(pool: PgPool, n: i64, tweak: impl FnOnce(&mut Config)) -> Rig {
    let fake = FakeGitHub::start().await.unwrap();
    let settings = fake.settings();
    let (srv, mail) = server(pool, |c| {
        c.github_app = Some(settings);
        tweak(c);
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let (_, me) = srv.call(Method::GET, "/me", Some(&owner), None).await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let team = text(&ws["team_id"]);
    let ws: Uuid = text(&ws["id"]).parse().unwrap();
    let installation = fake.install("ada", "acme", &[REPO]);
    sqlx::query(
        "INSERT INTO connections (id, workspace_id, provider, external_id, account, created_by)
         VALUES ($1, $2, 'github', $3, 'acme', $2)",
    )
    .bind(Uuid::now_v7())
    .bind(ws)
    .bind(installation.to_string())
    .execute(&srv.state.pg)
    .await
    .unwrap();
    // The team uses GitHub: its members may have agents read pull requests.
    sqlx::query(
        "INSERT INTO github_team_rules (workspace_id, team_id, enabled) VALUES ($1, $2, true)",
    )
    .bind(ws)
    .bind(team.parse::<Uuid>().unwrap())
    .execute(&srv.state.pg)
    .await
    .unwrap();
    let mut rig = Rig {
        me: text(&me["id"]).parse().unwrap(),
        srv,
        mail,
        fake,
        owner,
        ws,
        team,
        key: String::new(),
        issues: vec![],
    };
    rig.key = rig.key_for(&rig.owner, "read,write,comment").await;
    for i in 1..=n {
        rig.fake.put_pull(
            REPO,
            Pull::open(i, &format!("change {i}"), &format!("b{i}")),
        );
        let body = json!({"workspace": rig.ws, "team": "ENG", "title": format!("Issue {i}")});
        let (s, issue) = rig
            .srv
            .call(Method::POST, "/api/v1/issues", Some(&rig.key), Some(body))
            .await;
        assert_eq!(s, 200, "{issue}");
        let id = issue["id"]
            .as_str()
            .or_else(|| issue["issue"]["id"].as_str());
        rig.issues.push(id.unwrap().parse().unwrap());
    }
    rig
}
