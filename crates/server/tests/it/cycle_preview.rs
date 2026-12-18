//! A cycle rule is tried before it is saved: who may, that the cycles and moves told are those
//! the Mac's daily job then makes, and that nothing in the database changes.
use crate::automation_preview::{database, post, sign_in};
use crate::support::*;
use model::cycle_plan::{Cyc, Rule, TeamNode, inherit_rules, plan, unfinished};
use model::*;
use protocol::{Op, ServerMsg};
use serde_json::{Value as J, json};
use sqlx::PgPool;
use sync_server::Store;
use sync_server::testkit::{new_issue_fields, tx, user_ctx};
use uuid::Uuid;

async fn preview(srv: &Srv, ws: Uuid, team: Uuid, session: &str, rule: &J) -> (u16, J) {
    let url = format!(
        "{}/api/web/workspaces/{ws}/teams/{team}/cycle-rule/preview",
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

fn insert(model: ModelKind, id: Uuid, fields: Fields) -> Op {
    Op::Insert { model, id, fields }
}

async fn write(srv: &Srv, ws: Uuid, user: Uuid, ops: Vec<Op>) {
    let made = srv
        .state
        .engine
        .mutate(&user_ctx(ws, user), tx(ops))
        .await
        .unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_cycle_rule_is_tried_without_changing_anything(pool: PgPool) {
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

    let today =
        sqlx::query_scalar::<_, i64>("SELECT floor(extract(epoch FROM now()) / 86400)::int8")
            .fetch_one(&pool)
            .await
            .unwrap();

    // A team only the owner is in: a cycle that ended yesterday, with seven unfinished issues
    // and a finished one.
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
    let ended = cycle_id(hidden, 1);
    let cycle = Cycle {
        id: ended,
        team_id: hidden,
        number: 1,
        name: "Cycle 1".into(),
        starts_at: today - 14,
        ends_at: today - 1,
    };
    ops.push(insert(ModelKind::Cycle, ended, cycle.to_fields()));
    for n in 0..8 {
        let at = if n < 7 { todo } else { done };
        let mut fields = new_issue_fields(hidden, at, owner_id, &format!("secret {n}"), "a0");
        fields.insert("cycle_id".into(), Value::Id(ended));
        ops.push(insert(ModelKind::Issue, Uuid::now_v7(), fields));
    }
    write(&srv, ws, owner_id, ops).await;

    let typed = json!({"cadence_weeks": 2, "auto_start": true, "cooldown_days": 0,
        "rollover": true});
    // A read by each first, so that what a first request records about its sender is already
    // there. Not a preview: what a first preview wrote would then be in `before`.
    for who in [&owner, ada, bob, &stranger] {
        srv.http
            .get(format!("{}/api/web/session", srv.base))
            .header("cookie", format!("tl_session={who}"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
    }
    let before = database(&pool).await;

    let (s, told) = preview(&srv, ws, hidden, &owner, &typed).await;
    assert_eq!(s, 200, "{told}");
    assert_eq!(
        told["new_cycles"],
        json!([{"starts_on": today, "ends_on": today + 13},
            {"starts_on": today + 14, "ends_on": today + 27}])
    );
    assert_eq!(told["mac_will_run"], true, "{told}");
    let moves = &told["moves"][0];
    assert_eq!(moves["starts_on"], today, "{told}");
    assert_eq!(moves["total"], 7, "{told}");
    assert_eq!(moves["hidden"], 0, "{told}");
    assert_eq!(moves["examples"].as_array().unwrap().len(), 5, "{told}");
    assert_eq!(moves["examples"][0]["title"], "secret 0", "{told}");

    // An admin outside the team may set its rule: the true total, and not one title.
    let (s, j) = preview(&srv, ws, hidden, ada, &typed).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(
        j["moves"],
        json!([{"starts_on": today, "ends_on": today + 13, "total": 7, "hidden": 7,
            "examples": []}])
    );

    let off = json!({"cadence_weeks": 2, "auto_start": false, "cooldown_days": 0,
        "rollover": false});
    let (_, j) = preview(&srv, ws, hidden, &owner, &off).await;
    let nothing = json!({"mac_will_run": true, "new_cycles": [], "moves": []});
    assert_eq!(j, nothing);

    for (who, team, expected) in [
        (bob, eng, 403),
        (bob, hidden, 403),
        (&stranger, eng, 403),
        (&owner, Uuid::now_v7(), 404),
    ] {
        let (s, j) = preview(&srv, ws, team, who, &typed).await;
        assert_eq!(s, expected, "{j}");
        assert!(!j.to_string().contains("secret"), "{j}");
    }
    assert_eq!(database(&pool).await, before, "a preview writes nothing");

    // Saved with the same values, the Mac's job (the same calculation) does what was told.
    let id = cycle_rule_id(hidden);
    let rule = CycleRule {
        id,
        team_id: hidden,
        cadence_weeks: 2,
        auto_start: true,
        cooldown_days: 0,
        rollover: true,
    };
    let save = insert(ModelKind::CycleRule, id, rule.to_fields());
    write(&srv, ws, owner_id, vec![save]).await;
    assert_ne!(
        database(&pool).await,
        before,
        "the fingerprint sees a write"
    );

    let (_, told) = preview(&srv, ws, hidden, &owner, &typed).await;

    // What the Mac's job reads, plans and writes.
    let mut read = srv.state.store.begin(ws).await.unwrap();
    let rows = read
        .of_kinds(&[ModelKind::Cycle, ModelKind::Issue, ModelKind::WorkflowState])
        .await
        .unwrap();
    drop(read);
    let of = |model| rows.iter().filter(move |r| r.model == model);
    let cycles: Vec<Cyc> = of(ModelKind::Cycle).filter_map(Cyc::read).collect();
    let open: Vec<(Uuid, Uuid)> = of(ModelKind::Issue)
        .filter(|r| {
            let state = of(ModelKind::WorkflowState)
                .find(|s| Some(s.id) == r.id_field("state_id"))
                .map(|s| s.int("kind"));
            unfinished(r, state)
        })
        .filter_map(|r| Some((r.id, r.id_field("cycle_id")?)))
        .collect();
    let mut rules: Vec<Rule> =
        vec![Rule::read(&Row::new(ModelKind::CycleRule, id, rule.to_fields())).unwrap()];
    inherit_rules(
        &mut rules,
        [TeamNode {
            id: hidden,
            parent: None,
            inherits: 0,
        }],
    );
    let due = plan(today, &rules, &cycles, &open);
    let ops = due
        .new_cycles
        .iter()
        .map(|c| {
            let cycle = Cycle {
                id: c.id,
                team_id: c.team,
                number: c.number,
                name: format!("Cycle {}", c.number),
                starts_at: c.starts,
                ends_at: c.ends,
            };
            insert(ModelKind::Cycle, c.id, cycle.to_fields())
        })
        .collect();
    write(&srv, ws, owner_id, ops).await;
    let ops = due
        .moves
        .iter()
        .map(|&(issue, to)| Op::Update {
            model: ModelKind::Issue,
            id: issue,
            fields: Fields::from([("cycle_id".to_string(), Value::Id(to))]),
        })
        .collect();
    write(&srv, ws, owner_id, ops).await;

    let mut read = srv.state.store.begin(ws).await.unwrap();
    let rows = read
        .of_kinds(&[ModelKind::Cycle, ModelKind::Issue])
        .await
        .unwrap();
    drop(read);
    let made: Vec<(i64, i64)> = told["new_cycles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["starts_on"].as_i64().unwrap(),
                c["ends_on"].as_i64().unwrap(),
            )
        })
        .collect();
    let mut kept: Vec<(i64, i64)> = rows
        .iter()
        .filter(|r| r.model == ModelKind::Cycle && r.id != ended)
        .map(|r| (r.int("starts_at"), r.int("ends_at")))
        .collect();
    kept.sort();
    assert_eq!(kept, made);
    let current = rows
        .iter()
        .find(|r| r.model == ModelKind::Cycle && r.int("starts_at") == today)
        .unwrap();
    let moved = rows
        .iter()
        .filter(|r| r.model == ModelKind::Issue && r.id_field("cycle_id") == Some(current.id))
        .count();
    assert_eq!(json!(moved), told["moves"][0]["total"]);
    let (_, after) = preview(&srv, ws, hidden, &owner, &typed).await;
    assert_eq!(after, nothing, "nothing left to do");
}
