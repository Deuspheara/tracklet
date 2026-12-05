//! Notifications by email end to end (real Postgres + SMTP): what goes out, when, and once.
use crate::support;

use model::*;
use protocol::*;
use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;
use support::*;
use sync_server::Store;
use sync_server::testkit::{new_issue_fields, system_ctx, tx, user_ctx};
use uuid::Uuid;

const MINUTE: i64 = 60_000;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

#[sqlx::test(migrations = "../../migrations")]
async fn unread_notifications_are_mailed_once_and_read_ones_never(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let token = srv.sign_in(&mail, "owner@example.test").await;
    let (status, ws) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&token),
            Some(json!({"name": "Acme", "slug": "acme", "team_key": "ACM", "team_name": "Acme"})),
        )
        .await;
    assert_eq!(status, 200, "{ws}");
    let ws_id: Uuid = text(&ws["id"]).parse().unwrap();
    let team: Uuid = text(&ws["team_id"]).parse().unwrap();
    let st = srv.state.clone();
    let rows = st.store.begin(ws_id).await.unwrap().all().await.unwrap();
    let owner = rows
        .iter()
        .find(|r| r.model == ModelKind::User)
        .expect("the owner")
        .id;
    let state = rows
        .iter()
        .find(|r| r.model == ModelKind::WorkflowState)
        .expect("a status")
        .id;
    let system = system_ctx(ws_id, owner);
    let apply = async |ctx: &sync_server::AuthCtx, ops: Vec<Op>| {
        let r = st.engine.mutate(ctx, tx(ops)).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    };
    let bot = Uuid::now_v7();
    apply(
        &system,
        sync_server::testkit::user_ops(bot, "Bot", USER_AGENT, ROLE_MEMBER, &[team]),
    )
    .await;
    let prefs = |enabled| EmailPrefs {
        id: email_prefs_id(owner),
        user_id: owner,
        queue_id: ws_id,
        enabled,
        digest: false,
        kinds: EMAIL_KINDS_DEFAULT,
    };
    apply(
        &system,
        vec![Op::Insert {
            model: ModelKind::EmailPrefs,
            id: email_prefs_id(owner),
            fields: prefs(true).to_fields(),
        }],
    )
    .await;
    // The first look only notes where things stand.
    assert_eq!(
        server::notify_mail::run(&st, ws_id, now()).await.unwrap(),
        0
    );
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    // System writes notify nobody: the agent writes as itself.
    let by_bot = user_ctx(ws_id, bot);
    let assign = async |title: &str, key: &str| {
        let id = Uuid::now_v7();
        let mut fields = new_issue_fields(team, state, bot, title, key);
        fields.insert("id".into(), Value::Id(id));
        fields.insert("assignee_id".into(), Value::Id(owner));
        apply(
            &by_bot,
            vec![Op::Insert {
                model: ModelKind::Issue,
                id,
                fields,
            }],
        )
        .await;
    };
    assign("Rotate the keys", "a1").await;
    let soon = server::notify_mail::run(&st, ws_id, now()).await.unwrap();
    assert_eq!(soon, 0, "there is time to read it in the app");
    let later = now() + 2 * MINUTE;
    assert_eq!(
        server::notify_mail::run(&st, ws_id, later).await.unwrap(),
        1
    );
    let sent = mail.next().await;
    assert_eq!(sent.to, "owner@example.test");
    assert!(sent.body.contains("ACM-1 Rotate the keys"), "{}", sent.body);
    assert!(sent.body.contains("Bot assigned you"));
    assert!(sent.body.contains(&format!("{}/open#ACM-1", srv.base)));
    assert_eq!(
        server::notify_mail::run(&st, ws_id, later).await.unwrap(),
        0
    );

    // Read in the app before its time: never mailed.
    assign("Second", "a2").await;
    let unread: Vec<Uuid> = st
        .store
        .by_index(ws_id, ModelKind::Notification, "user_id", owner)
        .await
        .unwrap()
        .iter()
        .map(|n| n.id)
        .collect();
    let reads = unread
        .iter()
        .map(|id| Op::Update {
            model: ModelKind::Notification,
            id: *id,
            fields: Fields::from([("read_at".to_string(), Value::Int(now()))]),
        })
        .collect();
    apply(&system, reads).await;
    let later = now() + 2 * MINUTE;
    assert_eq!(
        server::notify_mail::run(&st, ws_id, later).await.unwrap(),
        0
    );
    mail.none().await;
}
