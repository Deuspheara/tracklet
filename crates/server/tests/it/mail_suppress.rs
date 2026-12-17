//! An address that bounced or complained gets no notification mail; the codes to sign in still
//! go to it, and erasing the account forgets it.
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
async fn a_bounced_address_gets_no_notification_but_still_its_codes(pool: PgPool) {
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
    let id = Uuid::now_v7();
    let mut fields = new_issue_fields(team, state, bot, "Rotate", "a1");
    fields.insert("id".into(), Value::Id(id));
    fields.insert("assignee_id".into(), Value::Id(owner));
    let ops = vec![Op::Insert {
        model: ModelKind::Issue,
        id,
        fields,
    }];
    st.engine
        .mutate(&user_ctx(ws_id, bot), tx(ops))
        .await
        .unwrap();

    server::mail_suppress::suppress(&pool, "Owner@Example.test", "bounce")
        .await
        .unwrap();
    let later = now() + 2 * MINUTE;
    assert_eq!(
        server::notify_mail::run(&st, ws_id, later).await.unwrap(),
        0
    );
    mail.none().await;
    // A code to sign in is never held back, even for that address.
    srv.sign_in(&mail, "owner@example.test").await;
    assert_eq!(server::mail_suppress::list(&pool).await.unwrap().len(), 1);

    // Mailed again once released: what waited goes out.
    assert!(
        server::mail_suppress::release(&pool, "owner@example.test")
            .await
            .unwrap()
    );
    assert!(
        !server::mail_suppress::release(&pool, "owner@example.test")
            .await
            .unwrap()
    );
    assert_eq!(
        server::notify_mail::run(&st, ws_id, later).await.unwrap(),
        1
    );
    assert!(mail.next().await.body.contains("ACM-1 Rotate"));
    assert!(
        server::mail_suppress::suppress(&pool, "x@example.test", "spam")
            .await
            .is_err()
    );
}
