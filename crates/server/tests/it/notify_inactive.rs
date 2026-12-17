//! Nobody who has not signed in for a month is mailed notifications; on their return what is
//! still unread goes out once.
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
async fn someone_away_for_a_month_gets_no_notification_mail(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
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
    let bot = Uuid::now_v7();
    let ops = sync_server::testkit::user_ops(bot, "Bot", USER_AGENT, ROLE_MEMBER, &[team]);
    st.engine.mutate(&system, tx(ops)).await.unwrap();
    let prefs = EmailPrefs {
        id: email_prefs_id(owner),
        user_id: owner,
        queue_id: ws_id,
        enabled: true,
        digest: false,
        kinds: EMAIL_KINDS_DEFAULT,
    };
    let insert = vec![Op::Insert {
        model: ModelKind::EmailPrefs,
        id: email_prefs_id(owner),
        fields: prefs.to_fields(),
    }];
    st.engine.mutate(&system, tx(insert)).await.unwrap();
    assert_eq!(
        server::notify_mail::run(&st, ws_id, now()).await.unwrap(),
        0
    );
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    let assign = async |title: &str, key: &str| {
        let id = Uuid::now_v7();
        let mut fields = new_issue_fields(team, state, bot, title, key);
        fields.insert("id".into(), Value::Id(id));
        fields.insert("assignee_id".into(), Value::Id(owner));
        let ops = vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields,
        }];
        let r = st
            .engine
            .mutate(&user_ctx(ws_id, bot), tx(ops))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    };
    // The last sign-in was 31 days ago.
    sqlx::query(
        "UPDATE api_tokens SET created_at = now() - interval '31 days', last_used_at = NULL",
    )
    .execute(&pool)
    .await
    .unwrap();
    assign("While away", "a1").await;
    assert_eq!(
        server::notify_mail::run(&st, ws_id, now() + 2 * MINUTE)
            .await
            .unwrap(),
        0
    );
    mail.none().await;

    // Back: what is still unread goes out once.
    sqlx::query("UPDATE api_tokens SET last_used_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        server::notify_mail::run(&st, ws_id, now() + 2 * MINUTE)
            .await
            .unwrap(),
        1
    );
    let sent = mail.next().await;
    assert!(sent.body.contains("ACM-1 While away"), "{}", sent.body);
    assert_eq!(
        server::notify_mail::run(&st, ws_id, now() + 3 * MINUTE)
            .await
            .unwrap(),
        0
    );
}
