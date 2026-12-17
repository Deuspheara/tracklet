//! A person in several workspaces gets one notification mail for all of them, not one each.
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
async fn a_person_in_two_workspaces_gets_one_mail(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let token = srv.sign_in(&mail, "owner@example.test").await;
    let st = srv.state.clone();
    let mut spaces = vec![];
    for (name, slug, key) in [("Acme", "acme", "ACM"), ("Beta", "beta", "BET")] {
        let (status, ws) = srv
            .call(
                Method::POST,
                "/workspaces",
                Some(&token),
                Some(json!({"name": name, "slug": slug, "team_key": key, "team_name": name})),
            )
            .await;
        assert_eq!(status, 200, "{ws}");
        let ws_id: Uuid = text(&ws["id"]).parse().unwrap();
        let team: Uuid = text(&ws["team_id"]).parse().unwrap();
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
        spaces.push((ws_id, team, state, owner, bot, key));
    }
    // The first look only notes where things stand.
    assert_eq!(server::notify_mail::run_all(&st, now()).await.unwrap(), 0);
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    for (ws_id, team, state, owner, bot, key) in &spaces {
        let id = Uuid::now_v7();
        let mut fields = new_issue_fields(*team, *state, *bot, &format!("Fix {key}"), "a1");
        fields.insert("id".into(), Value::Id(id));
        fields.insert("assignee_id".into(), Value::Id(*owner));
        let ops = vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields,
        }];
        let r = st
            .engine
            .mutate(&user_ctx(*ws_id, *bot), tx(ops))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    }
    let later = now() + 2 * MINUTE;
    assert_eq!(server::notify_mail::run_all(&st, later).await.unwrap(), 1);
    let sent = mail.next().await;
    assert_eq!(sent.to, "owner@example.test");
    for words in ["ACM-1 Fix ACM", "BET-1 Fix BET", "Acme: ", "Beta: "] {
        assert!(sent.body.contains(words), "{words}: {}", sent.body);
    }
    // Both are done: nothing more, in either.
    assert_eq!(server::notify_mail::run_all(&st, later).await.unwrap(), 0);
    mail.none().await;
}
