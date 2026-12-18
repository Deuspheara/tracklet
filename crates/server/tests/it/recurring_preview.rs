//! A recurring issue is tried before it is relied on: who may, that the day and due date told are
//! those of the issue then filed, and that nothing in the database changes.
use crate::automation_preview::{database, post, sign_in};
use crate::support::*;
use model::*;
use protocol::{Op, ServerMsg};
use serde_json::{Value as J, json};
use sqlx::PgPool;
use sync_server::Store;
use sync_server::testkit::{tx, user_ctx};
use uuid::Uuid;

async fn preview(srv: &Srv, ws: Uuid, team: Uuid, session: &str, rule: &J) -> (u16, J) {
    let url = format!(
        "{}/api/web/workspaces/{ws}/teams/{team}/recurring/preview",
        srv.base
    );
    let answer = srv
        .http
        .post(url)
        .header("cookie", format!("tl_session={session}"))
        .header("x-tracklet-web", "1")
        .json(rule)
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap_or(J::Null))
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_recurring_issue_is_tried_without_changing_anything(pool: PgPool) {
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
        ("bob@example.com", ROLE_MEMBER),
        ("gil@example.com", ROLE_GUEST),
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
    let (bob, guest) = (&people[0], &people[1]);
    let (stranger, _) = sign_in(&srv, "eve@example.com").await;

    let hidden = Uuid::now_v7();
    let ops = sync_server::default_team_ops(hidden, "Hidden", "HID", 1, &[owner_id]);
    let made = srv
        .state
        .engine
        .mutate(&user_ctx(ws, owner_id), tx(ops))
        .await
        .unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");

    let today =
        sqlx::query_scalar::<_, i64>("SELECT floor(extract(epoch FROM now()) / 86400)::int8")
            .fetch_one(&pool)
            .await
            .unwrap();
    let typed = json!({"title": "Rotate the keys", "unit": RECUR_DAY, "every": 3,
        "anchor": today - 10, "last_due": today - 10});

    // Once each first, so that what a first request records about its sender is already there.
    for who in [&owner, bob, guest, &stranger] {
        preview(&srv, ws, eng, who, &typed).await;
    }
    let before = database(&pool).await;

    let (s, told) = preview(&srv, ws, eng, bob, &typed).await;
    assert_eq!(s, 200, "{told}");
    // Ten days after the first, every three days: the next not yet past is in two days.
    assert_eq!(
        told,
        json!({"next": {"team_id": eng, "title": "Rotate the keys",
            "created_on": today, "due_on": today + 2}})
    );

    for (who, team, expected) in [
        (guest, eng, 403),
        (bob, hidden, 403),
        (&stranger, eng, 403),
        (&owner, Uuid::now_v7(), 404),
    ] {
        let (s, j) = preview(&srv, ws, team, who, &typed).await;
        assert_eq!(s, expected, "{j}");
    }
    for (field, value) in [
        ("unit", json!(9)),
        ("every", json!(0)),
        ("title", json!(" ")),
    ] {
        let mut broken = typed.clone();
        broken[field] = value;
        let (s, j) = preview(&srv, ws, eng, bob, &broken).await;
        assert_eq!(s, 400, "{field}: {j}");
    }
    assert_eq!(database(&pool).await, before, "a preview writes nothing");

    // Saved with the same values, the rule files what was told.
    let id = Uuid::now_v7();
    let rule = RecurringIssue {
        id,
        team_id: eng,
        title: "Rotate the keys".into(),
        description: String::new(),
        priority: 0,
        assignee_id: None,
        label_ids: vec![],
        project_id: None,
        estimate: None,
        unit: RECUR_DAY,
        every: 3,
        anchor: today - 10,
        last_due: today - 10,
        creator_id: owner_id,
        created_at: 0,
    };
    let save = Op::Insert {
        model: ModelKind::RecurringIssue,
        id,
        fields: rule.to_fields(),
    };
    let made = srv
        .state
        .engine
        .mutate(&user_ctx(ws, owner_id), tx(vec![save]))
        .await
        .unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");
    assert_ne!(
        database(&pool).await,
        before,
        "the fingerprint sees a write"
    );
    assert_eq!(srv.state.engine.run_recurrences(ws).await.unwrap(), 1);
    let filed = srv
        .state
        .store
        .begin(ws)
        .await
        .unwrap()
        .of_kinds(&[ModelKind::Issue])
        .await
        .unwrap();
    let filed = filed
        .iter()
        .find(|r| r.id == recurrence_issue_id(id, today + 2))
        .expect("filed on the day told, due on the date told");
    assert_eq!(filed.str("title"), "Rotate the keys");
    assert_eq!(filed.get("due_date"), Some(&Value::Int(today + 2)));
}
