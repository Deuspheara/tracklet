//! The recap of an agent session: what was done, what was not, what it flagged (TRK-444).
use crate::ai::Rig;
use crate::approval_diff::{asking_first, asks};
use crate::to_check::decide;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, CallState, NewCall};
use sqlx::PgPool;
use tools::Grant;
use uuid::Uuid;

/// A call of the run that the gate lets through or refuses at once.
async fn call(rig: &Rig, run: Option<Uuid>, tool: &str, input: J) -> (Uuid, CallState) {
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run,
        token: None,
        app_grant: None,
        tool: tool.into(),
        input,
        model_ref: None,
    };
    let id = call.id;
    (id, calls::start(&rig.srv.state, call).await.unwrap())
}

async fn get(rig: &Rig, session: &str, path: String) -> J {
    let (s, j) = rig.srv.call(Method::GET, &path, Some(session), None).await;
    assert_eq!(s, 200, "{j}");
    j
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_session_ends_with_what_was_done_left_and_flagged(pool: PgPool) {
    let rig = asking_first(pool, 2).await;
    let run = rig.a_run(rig.me).await;
    let path = format!("/workspaces/{}/ai/runs/{run}", rig.ws);

    let empty = get(&rig, &rig.owner, path.clone()).await;
    assert_eq!(
        empty["recap"],
        json!({"done": [], "not_done": [], "reported": null})
    );

    call(&rig, Some(run), "get_issue", json!({"issue": "ENG-1"})).await;
    let input = json!({"issue": "ENG-1", "state": "Done"});
    let (yes, asked) = asks(&rig, Some(run), "move_state", input).await;
    let (s, j) = decide(&rig, &asked, json!({"approve": true})).await;
    assert_eq!(s, 200, "{j}");
    calls::advance(&rig.srv.state, yes).await.unwrap();
    let input = json!({"issue": "ENG-2", "state": "Done"});
    let (no, asked) = asks(&rig, Some(run), "move_state", input).await;
    let (s, j) = decide(&rig, &asked, json!({"approve": false})).await;
    assert_eq!(s, 200, "{j}");
    calls::advance(&rig.srv.state, no).await.unwrap();
    // One still waiting is in neither list.
    let input = json!({"issue": "ENG-2", "body": "Later"});
    asks(&rig, Some(run), "comment", input).await;

    let said = json!({"not_done": ["  ENG-2 is still open  ", ""], "unsure": ["x".repeat(400)]});
    let (_, state) = call(&rig, Some(run), "report", said).await;
    assert!(matches!(state, CallState::Done { .. }), "{state:?}");

    let j = get(&rig, &rig.owner, path).await;
    let recap = &j["recap"];
    assert_eq!(recap["done"].as_array().unwrap().len(), 1, "{recap}");
    assert_eq!(recap["done"][0]["call_id"], json!(yes), "{recap}");
    assert_eq!(recap["done"][0]["tool"], "move_state", "{recap}");
    assert!(recap["done"][0]["summary"].is_string(), "{recap}");
    assert_eq!(recap["not_done"].as_array().unwrap().len(), 1, "{recap}");
    assert_eq!(recap["not_done"][0]["call_id"], json!(no), "{recap}");
    assert_eq!(recap["not_done"][0]["status"], "rejected", "{recap}");
    assert_eq!(
        recap["reported"],
        json!({"not_done": ["ENG-2 is still open"], "unsure": ["x".repeat(300)]}),
    );

    // The chat carries it too, and shows no card for what was flagged.
    let blocks = json!([
        {"type": "tool_use", "id": "toolu_r", "name": "report", "input": {}},
        {"type": "text", "text": "Done."}
    ]);
    sqlx::query(
        "INSERT INTO ai_messages (run_id, seq, role, content) VALUES ($1, 1, 'assistant', $2)",
    )
    .bind(run)
    .bind(blocks)
    .execute(&rig.srv.state.pg)
    .await
    .unwrap();
    let chat = get(
        &rig,
        &rig.owner,
        format!("/workspaces/{}/ai/chats/{run}", rig.ws),
    )
    .await;
    let turn = &chat["turns"][0];
    assert_eq!(turn["recap"], j["recap"], "{turn}");
    assert_eq!(
        turn["blocks"],
        json!([{"type": "text", "text": "Done."}]),
        "{turn}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_recap_is_only_for_who_may_read_the_whole_run(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    let other = rig.join("bob@example.com", 2).await;
    let run = rig.a_run(rig.me).await;
    // What reads the workspace at large may repeat anything its person can see.
    call(&rig, Some(run), "search_issues", json!({})).await;
    let j = get(
        &rig,
        &other,
        format!("/workspaces/{}/ai/runs/{run}", rig.ws),
    )
    .await;
    assert_eq!(j["hidden"], true, "{j}");
    assert_eq!(j["recap"], J::Null, "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn there_is_nothing_to_report_outside_a_session(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    let (_, state) = call(&rig, None, "report", json!({"unsure": ["?"]})).await;
    assert!(!matches!(state, CallState::Done { .. }), "{state:?}");
}
