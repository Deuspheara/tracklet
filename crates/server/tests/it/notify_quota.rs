//! The monthly limit of notification mails of a workspace: past it nothing more is mailed, what
//! was missed stays in the app, and the codes people sign in with never wait for it.
use crate::support::*;
use model::*;
use protocol::*;
use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;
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
async fn a_workspace_past_its_limit_gets_no_more_notification_mails(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |c| c.notification_mail_limit = 2).await;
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
    let id_of = |m: ModelKind| rows.iter().find(|r| r.model == m).expect("a row").id;
    let (owner, state) = (id_of(ModelKind::User), id_of(ModelKind::WorkflowState));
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
    let prefs = EmailPrefs {
        id: email_prefs_id(owner),
        user_id: owner,
        queue_id: ws_id,
        enabled: true,
        digest: false,
        kinds: EMAIL_KINDS_DEFAULT,
    };
    apply(
        &system,
        vec![Op::Insert {
            model: ModelKind::EmailPrefs,
            id: email_prefs_id(owner),
            fields: prefs.to_fields(),
        }],
    )
    .await;
    // The first look only notes where things stand. One mail of the month was already sent.
    server::mail_count::record(&pool, Some(ws_id), server::mail_count::Kind::Notification).await;
    assert_eq!(
        server::notify_mail::run(&st, ws_id, now()).await.unwrap(),
        0
    );
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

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
    assign("One", "a1").await;
    assert_eq!(
        server::notify_mail::run(&st, ws_id, now() + 2 * MINUTE)
            .await
            .unwrap(),
        1
    );
    assert!(mail.next().await.body.contains("ACM-1 One"));

    // The limit is reached: nothing goes out, now or later.
    assign("Two", "a2").await;
    let later = now() + 4 * MINUTE;
    assert_eq!(
        server::notify_mail::run(&st, ws_id, later).await.unwrap(),
        0
    );
    assert_eq!(
        server::notify_mail::run(&st, ws_id, later + MINUTE)
            .await
            .unwrap(),
        0
    );
    mail.none().await;
    // Both are still in the app.
    let kept = st
        .store
        .by_index(ws_id, ModelKind::Notification, "user_id", owner)
        .await
        .unwrap();
    assert_eq!(kept.len(), 2);
    // A code to sign in is never held back.
    srv.sign_in(&mail, "other@example.test").await;
}
