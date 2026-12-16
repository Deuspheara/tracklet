//! Before and after on what waits for a person, and no approval outlives the issue it showed
//! (TRK-444).
use crate::ai::{Rig, rig};
use crate::to_check::{decide, queue};
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, CallState, NewCall};
use sqlx::PgPool;
use tools::Grant;
use uuid::Uuid;

pub(crate) async fn asking_first(pool: PgPool, n: i64) -> Rig {
    let rig = rig(pool, n).await;
    let body = json!({"enabled": true, "confirm_writes": true, "pull_request_access": "members"});
    let (s, j) = rig.put_settings(&rig.owner, body).await;
    assert_eq!(s, 200, "{j}");
    rig
}

/// A call of the built-in agent that waits for the owner: its id and what to decide.
pub(crate) async fn asks(rig: &Rig, run: Option<Uuid>, tool: &str, input: J) -> (Uuid, J) {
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
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    let CallState::Waiting { approval, .. } = state else {
        panic!("{state:?}");
    };
    (id, json!({ "approval": approval }))
}

async fn issue(rig: &Rig, named: &str) -> J {
    let path = format!("/api/v1/issues/{named}?workspace={}", rig.ws);
    let (s, j) = rig.srv.call(Method::GET, &path, Some(&rig.key), None).await;
    assert_eq!(s, 200, "{j}");
    j
}

/// The diff of the only approval waiting, as `session` is shown it.
async fn diff(rig: &Rig, session: &str) -> J {
    let q = queue(rig, session, "").await;
    assert_eq!(q["items"].as_array().unwrap().len(), 1, "{q}");
    q["items"][0]["approval"]["diff"].clone()
}

fn one(diff: &J, field: &str) -> J {
    let found = diff
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["field"] == field);
    found
        .unwrap_or_else(|| panic!("no {field} in {diff}"))
        .clone()
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_changed_before_approval_is_asked_again_and_nothing_is_written(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    let input = json!({"issue": "ENG-1", "state": "Done"});
    let (_, asked) = asks(&rig, None, "move_state", input).await;
    let shown = one(&diff(&rig, &rig.owner).await, "state_id");
    assert_eq!(shown["to"], "Done", "{shown}");
    assert_ne!(shown["from"], "Done", "{shown}");

    rig.edit(1, json!({"state": "In Progress"})).await;
    let (s, stale) = decide(&rig, &asked, json!({"approve": true})).await;
    assert_eq!(
        (s, stale["decided"].as_str()),
        (200, Some("changed")),
        "{stale}"
    );
    assert_eq!(issue(&rig, "ENG-1").await["state"]["name"], "In Progress");
    // The new one shows the issue as it is now.
    let shown = one(&diff(&rig, &rig.owner).await, "state_id");
    assert_eq!(shown["from"], "In Progress", "{shown}");

    // What it neither shows nor writes may move on.
    rig.edit(1, json!({"priority": 1})).await;
    let (s, j) = decide(&rig, &stale, json!({"approve": true})).await;
    assert_eq!(
        (s, j["call"]["status"].as_str()),
        (200, Some("done")),
        "{j}"
    );
    assert_eq!(issue(&rig, "ENG-1").await["state"]["name"], "Done");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_edit_of_what_changed_meanwhile_is_not_written(pool: PgPool) {
    let rig = asking_first(pool, 2).await;
    let input = json!({"issue": "ENG-1", "title": "From the agent"});
    let (_, asked) = asks(&rig, None, "update_issue", input).await;
    let edit = json!({"approve": true, "input": {"issue": "ENG-1", "title": "From a person"}});

    rig.edit(1, json!({"title": "From someone else"})).await;
    let (s, stale) = decide(&rig, &asked, edit.clone()).await;
    assert_eq!(
        (s, stale["decided"].as_str()),
        (200, Some("changed")),
        "{stale}"
    );
    assert_eq!(issue(&rig, "ENG-1").await["title"], "From someone else");

    // It may not move elsewhere, and may write other fields of the same issue.
    let elsewhere = json!({"approve": true, "input": {"issue": "ENG-2", "title": "x"}});
    assert_eq!(decide(&rig, &stale, elsewhere).await.0, 409);
    let more = json!({"approve": true, "input": {
        "issue": "ENG-1", "title": "From a person", "priority": 2
    }});
    let (s, j) = decide(&rig, &stale, more).await;
    assert_eq!(
        (s, j["call"]["status"].as_str()),
        (200, Some("done")),
        "{j}"
    );
    let now = issue(&rig, "ENG-1").await;
    assert_eq!(now["title"], "From a person", "{now}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_approved_call_looks_again_just_before_writing(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    let run = rig.a_run(rig.me).await;
    let input = json!({"issue": "ENG-1", "title": "From the agent"});
    let (id, asked) = asks(&rig, Some(run), "update_issue", input).await;
    let (s, j) = decide(&rig, &asked, json!({"approve": true})).await;
    assert_eq!(s, 200, "{j}");
    // The run has not carried it on yet.
    rig.edit(1, json!({"title": "From someone else"})).await;
    let state = calls::advance(&rig.srv.state, id).await.unwrap();
    let CallState::Waiting { approval, .. } = state else {
        panic!("{state:?}");
    };
    assert_eq!(issue(&rig, "ENG-1").await["title"], "From someone else");

    let again = json!({ "approval": approval });
    let (s, j) = decide(&rig, &again, json!({"approve": true})).await;
    assert_eq!(s, 200, "{j}");
    let state = calls::advance(&rig.srv.state, id).await.unwrap();
    assert!(matches!(state, CallState::Done { .. }), "{state:?}");
    assert_eq!(issue(&rig, "ENG-1").await["title"], "From the agent");
}

#[sqlx::test(migrations = "../../migrations")]
async fn each_field_a_call_would_change_is_shown_before_and_after(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    rig.edit(1, json!({"description": "Old text", "priority": 3}))
        .await;
    let input = json!({
        "issue": "ENG-1", "title": "Issue 1", "description": "New text", "priority": 1,
        "assignee_id": rig.me.to_string(), "due_date": "2027-01-05"
    });
    let (_, asked) = asks(&rig, None, "update_issue", input).await;
    let all = diff(&rig, &rig.owner).await;
    let said = |field: &str| {
        let c = one(&all, field);
        (c["from"].clone(), c["to"].clone())
    };
    assert_eq!(said("description"), (json!("Old text"), json!("New text")));
    assert_eq!(said("priority"), (json!("Medium"), json!("Urgent")));
    assert_eq!(said("due_date"), (J::Null, json!("2027-01-05")));
    assert_eq!(said("assignee_id").0, J::Null);
    assert!(said("assignee_id").1.is_string(), "{all}");
    // Sent unchanged, so not a change.
    assert!(!all.to_string().contains("\"title\""), "{all}");
    // The overview shows the same.
    let path = format!("/workspaces/{}/ai", rig.ws);
    let (s, overview) = rig
        .srv
        .call(Method::GET, &path, Some(&rig.owner), None)
        .await;
    assert_eq!(s, 200, "{overview}");
    assert_eq!(overview["approvals"][0]["diff"], all, "{overview}");
    decide(&rig, &asked, json!({"approve": false})).await;

    let input = json!({"issue": "ENG-1", "body": "Looks done."});
    let (_, asked) = asks(&rig, None, "comment", input).await;
    assert_eq!(
        diff(&rig, &rig.owner).await,
        json!([{"field": "comment", "from": null, "to": "Looks done."}])
    );
    decide(&rig, &asked, json!({"approve": false})).await;

    let input = json!({"team": "ENG", "title": "A new one", "priority": 2});
    asks(&rig, None, "create_issue", input).await;
    let all = diff(&rig, &rig.owner).await;
    assert_eq!(one(&all, "title")["to"], "A new one");
    assert_eq!(one(&all, "title")["from"], J::Null);
    assert_eq!(one(&all, "priority")["to"], "High");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_reader_without_access_gets_no_diff(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    let input = json!({"issue": "ENG-1", "title": "Quiet words"});
    asks(&rig, None, "update_issue", input).await;
    assert_eq!(
        one(&diff(&rig, &rig.owner).await, "title")["to"],
        "Quiet words"
    );

    // What the agent writes with the tracker's tools is shown to the person it is for only:
    // an admin of the same team is told that something waits.
    let ann = rig.join("ann@example.test", ROLE_ADMIN).await;
    assert_eq!(diff(&rig, &ann).await, J::Null);
    let q = queue(&rig, &ann, "").await;
    assert!(!q.to_string().contains("Quiet words"), "{q}");

    // And that person, once outside the issue's team.
    let me = sqlx::query_scalar::<_, String>("SELECT email FROM accounts WHERE id = $1")
        .bind(rig.me)
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    rig.remove(&me, false).await;
    assert_eq!(diff(&rig, &rig.owner).await, J::Null);
    let path = format!("/workspaces/{}/ai", rig.ws);
    let (_, overview) = rig
        .srv
        .call(Method::GET, &path, Some(&rig.owner), None)
        .await;
    assert!(overview["approvals"][0].get("diff").is_none(), "{overview}");
}
