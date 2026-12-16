//! "To check" (TRK-443): one queue of what waits for a person, and no agent checks its own work.
use crate::ai::{Rig, rig};
use crate::support::text;
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use uuid::Uuid;

const LINK: &str = "link_pr_to_issue";

async fn queue(rig: &Rig, session: &str, query: &str) -> J {
    let url = format!(
        "{}/api/web/workspaces/{}/review?{query}",
        rig.srv.base, rig.ws
    );
    let answer = rig
        .srv
        .http
        .get(url)
        .header("cookie", format!("tl_session={session}"))
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status().as_u16(), 200);
    answer.json().await.unwrap()
}

/// A call that waits for the owner: it would comment on the pull request.
async fn asks(rig: &Rig, n: i64) -> J {
    let input = json!({
        "issue": format!("ENG-{n}"), "pull_request": format!("acme/app#{n}"), "comment": "First."
    });
    let asked = rig.call(&rig.key, LINK, input).await;
    assert_eq!(asked["status"], "waiting", "{asked}");
    asked
}

async fn decide(rig: &Rig, asked: &J, body: J) -> (u16, J) {
    let approval = asked["approval"].as_str().unwrap();
    let path = format!("/workspaces/{}/ai/approvals/{approval}", rig.ws);
    rig.srv
        .call(Method::POST, &path, Some(&rig.owner), Some(body))
        .await
}

async fn system_insert(rig: &Rig, model: ModelKind, id: Uuid, fields: Fields) {
    let system = sync_server::testkit::system_ctx(rig.ws, rig.me);
    let op = protocol::Op::Insert { model, id, fields };
    rig.srv
        .state
        .engine
        .mutate(&system, sync_server::transaction(vec![op]))
        .await
        .unwrap();
}

/// Turn triage on and put `issue` in the queue.
async fn in_triage(rig: &Rig, issue: Uuid) {
    let team: Uuid = rig.team.parse().unwrap();
    let id = team_triage_id(team);
    let rule = TeamTriage {
        id,
        team_id: team,
        enabled: true,
        require_priority: false,
    };
    system_insert(rig, ModelKind::TeamTriage, id, rule.to_fields()).await;
    let id = issue_triage_id(issue);
    let mark = IssueTriage {
        id,
        team_id: team,
        issue_id: issue,
        snoozed_until: None,
    };
    system_insert(rig, ModelKind::IssueTriage, id, mark.to_fields()).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn approvals_are_listed_edited_and_rejected_with_a_reason(pool: PgPool) {
    let rig = rig(pool, 2).await;
    let first = asks(&rig, 1).await;
    let second = asks(&rig, 2).await;

    let q = queue(&rig, &rig.owner, "").await;
    let items = q["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{q}");
    // Oldest first.
    assert_eq!(items[0]["kind"], "approval");
    assert_eq!(items[0]["approval"]["id"], first["approval"]);
    assert_eq!(items[0]["team_id"], rig.team.as_str());
    assert_eq!(q["teams"], json!([{"id": rig.team, "count": 2}]));
    // Another member is not asked.
    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;
    assert_eq!(queue(&rig, &bob, "").await["items"], json!([]));

    // An edit may not move the change elsewhere; the approval keeps waiting.
    let elsewhere = json!({"approve": true, "input": {
        "issue": "ENG-2", "pull_request": "acme/app#1", "comment": "First."
    }});
    assert_eq!(decide(&rig, &first, elsewhere).await.0, 409);
    let edited = json!({"approve": true, "input": {
        "issue": "ENG-1", "pull_request": "acme/app#1", "comment": "Edited by a person."
    }});
    let (s, j) = decide(&rig, &first, edited).await;
    assert_eq!(
        (s, j["call"]["status"].as_str()),
        (200, Some("done")),
        "{j}"
    );
    let comments = format!("{:?}", rig.fake.comments("acme/app", 1));
    assert!(comments.contains("Edited by a person."), "{comments}");

    let long = json!({"approve": false, "reason": "x".repeat(1001)});
    assert_eq!(decide(&rig, &second, long).await.0, 400);
    let no = json!({"approve": false, "reason": "Wrong pull request."});
    let (s, j) = decide(&rig, &second, no).await;
    assert_eq!(s, 200, "{j}");
    // The agent is told why.
    let call = text(&second["call"]);
    let path = format!("/api/v1/ai/calls/{call}?workspace={}", rig.ws);
    let (_, later) = rig.srv.call(Method::GET, &path, Some(&rig.key), None).await;
    assert_eq!(later["status"], "rejected", "{later}");
    assert_eq!(later["reason"], "Wrong pull request.", "{later}");
    assert_eq!(queue(&rig, &rig.owner, "").await["items"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_agent_does_not_take_its_own_issue_out_of_triage(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let issue = rig.issues[0];
    in_triage(&rig, issue).await;

    let q = queue(&rig, &rig.owner, &format!("team={}", rig.team)).await;
    assert_eq!(q["items"][0]["kind"], "triage", "{q}");
    assert_eq!(q["items"][0]["waiting"]["issue"]["id"], issue.to_string());
    assert_eq!(q["snoozed"], 0);

    let path = format!("/api/v1/issues/{issue}");
    let close = json!({"workspace": rig.ws, "state": "Done"});
    let (s, j) = rig
        .srv
        .call(Method::PATCH, &path, Some(&rig.key), Some(close))
        .await;
    assert_eq!(s, 403, "{j}");
    // Anything else about it is still the agent's to change.
    rig.edit(1, json!({"title": "Better title"})).await;
    assert_eq!(
        queue(&rig, &rig.owner, "").await["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // The person themself decides.
    let url = format!(
        "{}/api/web/workspaces/{}/issues/{issue}/triage",
        rig.srv.base, rig.ws
    );
    let answer = rig
        .srv
        .http
        .post(url)
        .header("cookie", format!("tl_session={}", rig.owner))
        .header("x-tracklet-web", "1")
        .json(&json!({"action": "accept"}))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status().as_u16(), 200);
    assert_eq!(queue(&rig, &rig.owner, "").await["items"], json!([]));
}
