//! A workspace whose Sentry is the stand-in.
use super::{Rig, VAULT};
use crate::support::{server, text};

use connectors::fake::sentry::{CLIENT_ID, CLIENT_SECRET, FakeSentry, SLUG};
use reqwest::Method;
use serde_json::json;
use server::config::SentryConfig;
use sqlx::PgPool;

pub(super) async fn rig(pool: PgPool) -> Rig {
    rig_with(pool, |_| {}).await
}

/// The same, on a server set up further by `tweak`.
pub(super) async fn rig_with(pool: PgPool, tweak: impl FnOnce(&mut server::config::Config)) -> Rig {
    let fake = FakeSentry::start().await.unwrap();
    let url = fake.url.clone();
    let (srv, mail) = server(pool, |c| {
        c.secret_key = Some("test-key-test-key-test-key-test-key".into());
        c.vault_keys = Some(server::vault::VaultKeys::parse(VAULT).unwrap());
        c.sentry = Some(SentryConfig {
            url: url.clone(),
            client_id: CLIENT_ID.into(),
            client_secret: CLIENT_SECRET.into(),
            slug: SLUG.into(),
            link_url: Some("https://sentry.example.test".into()),
            regions: vec![format!("{url}/us"), format!("{url}/de")],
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
    fake.project("api");
    fake.project("web");
    Rig {
        ws: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        srv,
        fake,
        owner,
    }
}
