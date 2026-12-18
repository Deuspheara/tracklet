//! An automatic-closing rule is tried before it is saved: who may, what they are told, and that
//! nothing in the database changes.
use crate::support::*;
use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use sync_server::testkit::{new_issue_fields, tx, user_ctx};
use uuid::Uuid;

pub(crate) async fn sign_in(srv: &Srv, email: &str) -> (String, Uuid) {
    let body = json!({ "email": email });
    let (s, j) = srv
        .call(Method::POST, "/auth/dev-login", None, Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let account = text(&j["account_id"]).parse().unwrap();
    (text(&j["session_token"]), account)
}

pub(crate) async fn post(srv: &Srv, path: &str, token: &str, body: J) -> J {
    let (s, j) = srv.call(Method::POST, path, Some(token), Some(body)).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

/// Ask, as the browser app does, what closing after `close` and archiving after `archive` days
/// would do to `team`.
async fn preview(
    srv: &Srv,
    ws: Uuid,
    team: Uuid,
    session: &str,
    close: i64,
    archive: i64,
) -> (u16, J) {
    let url = format!(
        "{}/api/web/workspaces/{ws}/teams/{team}/automation/preview",
        srv.base
    );
    let answer = srv
        .http
        .post(url)
        .header("cookie", format!("tl_session={session}"))
        .header("x-tracklet-web", "1")
        .json(&json!({"close_after_days": close, "archive_after_days": archive}))
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap_or(J::Null))
}

/// A fingerprint of every table: rows, log, applied writes, notifications, queues and all.
pub(crate) async fn database(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT table_name::text, md5(query_to_xml(
             format('SELECT t::text AS r FROM %I t ORDER BY 1', table_name),
             false, false, '')::text)
         FROM information_schema.tables
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE'
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_admin_tries_a_rule_without_changing_anything_or_reading_more(pool: PgPool) {
    let srv = replica(pool.clone(), |c| {
        c.dev_auth = true;
        c.rate_limit_per_sec = 10_000.0;
    })
    .await;
    let (owner, owner_id) = sign_in(&srv, "alice@example.com").await;
    let body =
        json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"});
    let made = post(&srv, "/workspaces", &owner, body).await;
    let ws: Uuid = text(&made["id"]).parse().unwrap();
    let eng: Uuid = text(&made["team_id"]).parse().unwrap();

    let mut people = vec![];
    for (email, role) in [
        ("ada@example.com", ROLE_ADMIN),
        ("bob@example.com", ROLE_MEMBER),
    ] {
        let invite = json!({"email": email, "role": role, "team_id": eng});
        let inv = post(
            &srv,
            &format!("/workspaces/{ws}/invitations"),
            &owner,
            invite,
        )
        .await;
        let (token, _) = sign_in(&srv, email).await;
        let accept = json!({"token": inv["token"]});
        post(&srv, "/invitations/accept", &token, accept).await;
        people.push(token);
    }
    let (ada, bob) = (&people[0], &people[1]);
    let (stranger, _) = sign_in(&srv, "eve@example.com").await;

    // A team only the owner is in, with seven open and one finished issue nobody touched.
    let hidden = Uuid::now_v7();
    let mut ops = sync_server::default_team_ops(hidden, "Hidden", "HID", 1, &[owner_id]);
    let state = |kind: i64| {
        ops.iter()
            .find_map(|op| match op {
                Op::Insert {
                    model: ModelKind::WorkflowState,
                    id,
                    fields,
                } => (fields.get("kind") == Some(&Value::Int(kind))).then_some(*id),
                _ => None,
            })
            .unwrap()
    };
    let (todo, done) = (state(STATE_TODO), state(STATE_DONE));
    for n in 0..8 {
        let at = if n < 7 { todo } else { done };
        ops.push(Op::Insert {
            model: ModelKind::Issue,
            id: Uuid::now_v7(),
            fields: new_issue_fields(hidden, at, owner_id, &format!("secret {n}"), "a0"),
        });
    }
    let made = srv
        .state
        .engine
        .mutate(&user_ctx(ws, owner_id), tx(ops))
        .await
        .unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");

    // Once each first, so that what a first request records about its sender is already there.
    for who in [&owner, ada, bob, &stranger] {
        preview(&srv, ws, hidden, who, 30, 60).await;
    }
    let before = database(&pool).await;

    let (s, j) = preview(&srv, ws, hidden, &owner, 30, 60).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["close"]["total"], 7, "{j}");
    assert_eq!(j["close"]["hidden"], 0, "{j}");
    assert_eq!(j["close"]["examples"].as_array().unwrap().len(), 5, "{j}");
    assert_eq!(j["close"]["examples"][0]["title"], "secret 0", "{j}");
    assert_eq!(j["archive"]["total"], 1, "{j}");
    assert_eq!(j["archive"]["examples"][0]["identifier"], "HID-8", "{j}");

    // An admin outside the team may set its rule: the true totals, and not one title.
    let (s, j) = preview(&srv, ws, hidden, ada, 30, 60).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(
        j,
        json!({
            "close": {"total": 7, "hidden": 7, "examples": []},
            "archive": {"total": 1, "hidden": 1, "examples": []},
        })
    );

    let (_, j) = preview(&srv, ws, hidden, &owner, 0, 0).await;
    assert_eq!(
        (&j["close"]["total"], &j["archive"]["total"]),
        (&json!(0), &json!(0))
    );

    for (who, team, expected) in [
        (bob, eng, 403),
        (bob, hidden, 403),
        (&stranger, eng, 403),
        (&owner, Uuid::now_v7(), 404),
    ] {
        let (s, j) = preview(&srv, ws, team, who, 30, 60).await;
        assert_eq!(s, expected, "{j}");
        assert!(!j.to_string().contains("secret"), "{j}");
    }
    assert_eq!(database(&pool).await, before, "a preview writes nothing");

    // The fingerprint does see a write.
    let rule = TeamAutomation {
        id: team_automation_id(hidden),
        team_id: hidden,
        close_after_days: 30,
        archive_after_days: 60,
    };
    let save = Op::Insert {
        model: ModelKind::TeamAutomation,
        id: rule.id,
        fields: rule.to_fields(),
    };
    let made = srv
        .state
        .engine
        .mutate(&user_ctx(ws, owner_id), tx(vec![save]))
        .await
        .unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");
    assert_ne!(database(&pool).await, before);
}
