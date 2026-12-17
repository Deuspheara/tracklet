//! Who prepared and who validated what agents changed (TRK-444).
use crate::ai::{Rig, rig};
use crate::approval_diff::{asking_first, asks};
use crate::journal::{entry, journal, web};
use crate::to_check::decide;
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, CallState, NewCall};
use sqlx::PgPool;
use tools::Grant;
use uuid::Uuid;

/// The journal's line of `field` on issue `named`, as `session` is shown it.
pub(crate) async fn line(rig: &Rig, session: &str, named: &str, field: &str) -> J {
    let all = journal(rig, session, "").await;
    let of_issue: Vec<J> = all
        .into_iter()
        .filter(|e| e["issue"]["identifier"] == named)
        .collect();
    entry(&of_issue, "change", Some(field)).clone()
}

pub(crate) async fn approve(rig: &Rig, id: Uuid, asked: &J, body: J) {
    let (s, j) = decide(rig, asked, body).await;
    assert_eq!((s, j["decided"].as_str()), (200, Some("taken")), "{j}");
    let state = calls::advance(&rig.srv.state, id).await.unwrap();
    assert!(matches!(state, CallState::Done { .. }), "{state:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_change_made_without_asking_says_automatic(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let run = rig.a_run(rig.me).await;
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run: Some(run),
        token: None,
        app_grant: None,
        tool: "move_state".into(),
        input: json!({"issue": "ENG-1", "state": "Done"}),
        model_ref: None,
    };
    let id = call.id;
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    assert!(matches!(state, CallState::Done { .. }), "{state:?}");

    let line_ = line(&rig, &rig.owner, "ENG-1", "state_id").await;
    assert_eq!(line_["call_id"], json!(id), "{line_}");
    assert_eq!(line_["run_id"], json!(run), "{line_}");
    let signature = &line_["signature"];
    assert_eq!(signature["prepared_by"], "assistant", "{line_}");
    assert_eq!(signature["for_name"], "ada", "{line_}");
    assert_eq!(signature["how"], "automatic", "{line_}");
    assert_eq!(signature["validated_by"], J::Null, "{line_}");

    // A call from before this was recorded says nothing.
    sqlx::query("UPDATE ai_tool_calls SET unasked = NULL")
        .execute(&rig.srv.state.pg)
        .await
        .unwrap();
    let old = line(&rig, &rig.owner, "ENG-1", "state_id").await;
    assert_eq!(old["signature"], J::Null, "{old}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_approval_is_signed_by_who_gave_it_and_says_if_it_was_edited(pool: PgPool) {
    let rig = asking_first(pool, 2).await;
    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;
    let input = json!({"issue": "ENG-1", "state": "Done"});
    let (first, asked) = asks(&rig, None, "move_state", input).await;
    approve(&rig, first, &asked, json!({"approve": true})).await;
    let input = json!({"issue": "ENG-2", "state": "Done"});
    let (second, asked) = asks(&rig, None, "move_state", input).await;
    let edited = json!({"issue": "ENG-2", "state": "In Progress"});
    approve(
        &rig,
        second,
        &asked,
        json!({"approve": true, "input": edited}),
    )
    .await;

    // Another member who sees the line is told who approved.
    for session in [&rig.owner, &bob] {
        let plain = line(&rig, session, "ENG-1", "state_id").await;
        assert_eq!(plain["signature"]["how"], "approved", "{plain}");
        assert_eq!(plain["signature"]["validated_by"], "ada", "{plain}");
        assert!(plain["signature"]["at"].is_i64(), "{plain}");
        let changed = line(&rig, session, "ENG-2", "state_id").await;
        assert_eq!(changed["signature"]["how"], "approved_edited", "{changed}");
    }

    // The list of what agents did signs its calls too.
    let path = format!("/workspaces/{}/ai", rig.ws);
    let (s, j) = rig
        .srv
        .call(Method::GET, &path, Some(&rig.owner), None)
        .await;
    assert_eq!(s, 200, "{j}");
    let listed = j["calls"].as_array().unwrap();
    let found = listed.iter().find(|c| c["id"] == json!(first)).unwrap();
    assert_eq!(found["signature"]["validated_by"], "ada", "{found}");

    // The one who approved is gone: approved still, by nobody we can name.
    sqlx::query("UPDATE ai_approvals SET decided_by = $1")
        .bind(Uuid::now_v7())
        .execute(&rig.srv.state.pg)
        .await
        .unwrap();
    let gone = line(&rig, &rig.owner, "ENG-1", "state_id").await;
    assert_eq!(gone["signature"]["how"], "approved", "{gone}");
    assert_eq!(gone["signature"]["validated_by"], J::Null, "{gone}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_change_under_a_batch_is_signed_by_who_allowed_the_batch(pool: PgPool) {
    let rig = asking_first(pool, 2).await;
    // Only the batch spares the second call from asking.
    let run = rig.a_run(rig.me).await;
    let input = json!({"issue": "ENG-1", "state": "Done"});
    let (first, asked) = asks(&rig, Some(run), "move_state", input).await;
    approve(&rig, first, &asked, json!({"approve": true, "batch": 3})).await;
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run: Some(run),
        token: None,
        app_grant: None,
        tool: "move_state".into(),
        input: json!({"issue": "ENG-2", "state": "Done"}),
        model_ref: None,
    };
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    assert!(matches!(state, CallState::Done { .. }), "{state:?}");
    let second = line(&rig, &rig.owner, "ENG-2", "state_id").await;
    assert_eq!(second["signature"]["how"], "batch", "{second}");
    assert_eq!(second["signature"]["validated_by"], "ada", "{second}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_outside_agent_is_only_said_to_have_prepared_it(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;
    rig.edit(1, json!({"priority": 1})).await;
    let mine = line(&rig, &rig.owner, "ENG-1", "priority").await;
    let signature = &mine["signature"];
    assert_eq!(signature["prepared_by"], "key", "{mine}");
    assert_eq!(signature["prepared_name"], "agent", "{mine}");
    assert_eq!(signature["how"], J::Null, "{mine}");
    assert_eq!(signature["validated_by"], J::Null, "{mine}");
    // The key's name is its owner's and the admins' to see.
    let theirs = line(&rig, &bob, "ENG-1", "priority").await;
    assert_eq!(theirs["signature"]["prepared_by"], "key", "{theirs}");
    assert_eq!(theirs["signature"]["prepared_name"], J::Null, "{theirs}");

    // What a person does is signed by nobody else.
    let path = format!("/api/web/workspaces/{}/issues/{}", rig.ws, rig.issues[0]);
    let answer = rig
        .srv
        .http
        .patch(format!("{}{path}", rig.srv.base))
        .header("cookie", format!("tl_session={}", rig.owner))
        .header("x-tracklet-web", "1")
        .json(&json!({"title": "By hand"}))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status().as_u16(), 200);
    let by_hand = line(&rig, &rig.owner, "ENG-1", "title").await;
    assert_eq!(by_hand["signature"], J::Null, "{by_hand}");
    assert_eq!(by_hand["call_id"], J::Null, "{by_hand}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_outside_agents_approved_change_says_who_approved_it(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    let (token,): (Uuid,) =
        sqlx::query_as("SELECT id FROM api_tokens WHERE name = 'agent' AND kind <> 'session'")
            .fetch_one(&rig.srv.state.pg)
            .await
            .unwrap();
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run: None,
        token: Some(token),
        app_grant: None,
        tool: "move_state".into(),
        input: json!({"issue": "ENG-1", "state": "Done"}),
        model_ref: None,
    };
    let id = call.id;
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    let CallState::Waiting { approval, .. } = state else {
        panic!("{state:?}");
    };
    let asked = json!({ "approval": approval });
    approve(&rig, id, &asked, json!({"approve": true})).await;

    let signed = line(&rig, &rig.owner, "ENG-1", "state_id").await;
    let signature = &signed["signature"];
    assert_eq!(signature["prepared_by"], "key", "{signed}");
    assert_eq!(signature["how"], "approved", "{signed}");
    assert_eq!(signature["validated_by"], "ada", "{signed}");
    assert!(signature["at"].is_i64(), "{signed}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_change_by_an_agent_member_names_the_member_not_the_key(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;
    let path = format!("/workspaces/{}/agents", rig.ws);
    let body = json!({"name": "helper", "team_ids": [rig.team], "scopes": "read write comment"});
    let (s, agent) = rig
        .srv
        .call(Method::POST, &path, Some(&rig.owner), Some(body))
        .await;
    assert_eq!(s, 200, "{agent}");
    // A second key of the same member, under a name of its own.
    let token = agent["token"].as_str().unwrap().to_string();
    sqlx::query("UPDATE api_tokens SET name = 'nightly key' WHERE name = 'helper'")
        .execute(&rig.srv.state.pg)
        .await
        .unwrap();
    let path = format!("/api/v1/issues/{}", rig.issues[0]);
    let body = json!({"workspace": rig.ws, "priority": 1});
    let (s, j) = rig
        .srv
        .call(Method::PATCH, &path, Some(&token), Some(body))
        .await;
    assert_eq!(s, 200, "{j}");

    let admin = line(&rig, &rig.owner, "ENG-1", "priority").await;
    assert_eq!(
        admin["signature"]["prepared_name"], "nightly key",
        "{admin}"
    );
    let member = line(&rig, &bob, "ENG-1", "priority").await;
    assert_eq!(member["signature"]["prepared_name"], J::Null, "{member}");
    assert_eq!(member["via"], J::Null, "{member}");
    // `for_name` is the member the line is already recorded under.
    assert_eq!(member["signature"]["for_name"], "helper", "{member}");
    assert_eq!(member["actor"]["name"], "helper", "{member}");
    assert!(!member.to_string().contains("nightly key"), "{member}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_issue_page_signs_the_same_lines_as_the_journal(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let run = rig.a_run(rig.me).await;
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run: Some(run),
        token: None,
        app_grant: None,
        tool: "move_state".into(),
        input: json!({"issue": "ENG-1", "state": "Done"}),
        model_ref: None,
    };
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    assert!(matches!(state, CallState::Done { .. }), "{state:?}");

    let (s, page) = web(&rig, Method::GET, &rig.owner, "/issues/ENG-1", None).await;
    assert_eq!(s, 200, "{page}");
    let changes = page["activity"].as_array().unwrap();
    let moved = changes.iter().find(|a| a["field"] == "state_id").unwrap();
    let told = line(&rig, &rig.owner, "ENG-1", "state_id").await;
    assert_eq!(moved["signature"], told["signature"], "{page}");
    // The issue was made with a key: its creation is signed as in the journal too.
    let all = journal(&rig, &rig.owner, "").await;
    let made = all
        .iter()
        .find(|e| e["kind"] == "created" && e["issue"]["identifier"] == "ENG-1")
        .unwrap();
    assert_eq!(page["created_signature"]["prepared_by"], "key", "{page}");
    assert_eq!(page["created_signature"], made["signature"], "{page}");
}
