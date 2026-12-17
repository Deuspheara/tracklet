//! A workspace whose Slack is the stand-in.
use super::{Rig, TEAM, VAULT};
use crate::support::{server, text};

use connectors::fake::slack::{APP_ID, CLIENT_ID, CLIENT_SECRET, FakeSlack, SIGNING_SECRET};
use reqwest::Method;
use serde_json::json;
use server::config::SlackConfig;
use sqlx::PgPool;

pub(super) async fn rig(pool: PgPool) -> Rig {
    rig_with(pool, |_| {}).await
}

/// The same, on a server set up further by `tweak`.
pub(super) async fn rig_with(pool: PgPool, tweak: impl FnOnce(&mut server::config::Config)) -> Rig {
    let fake = FakeSlack::start().await.unwrap();
    let url = fake.url.clone();
    let (srv, mail) = server(pool, |c| {
        c.secret_key = Some("test-key-test-key-test-key-test-key".into());
        c.vault_keys = Some(server::vault::VaultKeys::parse(VAULT).unwrap());
        c.slack = Some(SlackConfig {
            client_id: CLIENT_ID.into(),
            client_secret: CLIENT_SECRET.into(),
            signing_secret: SIGNING_SECRET.into(),
            app_id: APP_ID.into(),
            api_url: format!("{url}/api"),
            web_url: url,
        });
        tweak(c);
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    fake.channel(TEAM, "C0ENG", "eng", false);
    fake.channel(TEAM, "C0EXT", "with-partner", true);
    Rig {
        ws: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        srv,
        fake,
        owner,
        mail,
    }
}
