//! "To check" (TRK-443): one queue of what waits for a person, and no agent checks its own work.
use crate::ai::{Rig, rig};
use crate::support::text;
use model::*;
use protocol::{BootstrapFrame, Codec, Op, ServerMsg, read_length_prefixed};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, CallState, NewCall};
use sqlx::PgPool;
use tools::Grant;
use uuid::Uuid;

const LINK: &str = "link_pr_to_issue";

pub(crate) async fn queue(rig: &Rig, session: &str, query: &str) -> J {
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

pub(crate) async fn decide(rig: &Rig, asked: &J, body: J) -> (u16, J) {
    let approval = asked["approval"].as_str().unwrap();
    let path = format!("/workspaces/{}/ai/approvals/{approval}", rig.ws);
    rig.srv
        .call(Method::POST, &path, Some(&rig.owner), Some(body))
        .await
}

async fn system_insert(rig: &Rig, model: ModelKind, id: Uuid, fields: Fields) {
    let system = sync_server::testkit::system_ctx(rig.ws, rig.me);
    let op = Op::Insert { model, id, fields };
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
    // What the agent wants to write, as the decision takes it back.
    assert_eq!(
        items[0]["approval"]["input"],
        json!({"issue": "ENG-1", "pull_request": "acme/app#1", "comment": "First."})
    );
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
    // Nor may it take it out of the queue another way.
    for way in ["archive", "trash"] {
        let body = json!({"workspace": rig.ws});
        let (s, j) = rig
            .srv
            .call(
                Method::POST,
                &format!("{path}/{way}"),
                Some(&rig.key),
                Some(body),
            )
            .await;
        assert_eq!(s, 403, "{way}: {j}");
    }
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

/// Where the workspace's log ends, as a client that just loaded it knows.
async fn tip(rig: &Rig) -> i64 {
    let url = format!("{}/sync/bootstrap?workspace={}", rig.srv.base, rig.ws);
    let answer = rig.srv.http.get(url).bearer_auth(&rig.key).send().await;
    let mut frames = answer.unwrap().bytes().await.unwrap().to_vec();
    while let Some(frame) = read_length_prefixed(&mut frames) {
        let frame = Codec::default().decode::<BootstrapFrame>(&frame);
        if let BootstrapFrame::Meta { sync_id, .. } = frame.unwrap() {
            return sync_id;
        }
    }
    panic!("a bootstrap without its meta frame");
}

/// The same holds on the sync socket, which a key may write through without the public API.
#[sqlx::test(migrations = "../../migrations")]
async fn the_sync_socket_holds_a_key_to_the_same_rule(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let issue = rig.issues[0];
    in_triage(&rig, issue).await;
    let cursor = tip(&rig).await;
    let mut socket = rig.srv.live_socket(rig.ws, &rig.key, cursor).await;

    let team: Uuid = rig.team.parse().unwrap();
    let trash = IssueTrash {
        id: issue_trash_id(issue),
        team_id: team,
        issue_id: issue,
        deleted_at: 0,
    };
    let mark = issue_triage_id(issue);
    let ways = [
        Op::Archive {
            model: ModelKind::Issue,
            id: issue,
        },
        Op::Delete {
            model: ModelKind::Issue,
            id: issue,
        },
        Op::Delete {
            model: ModelKind::IssueTriage,
            id: mark,
        },
        Op::Update {
            model: ModelKind::IssueTriage,
            id: mark,
            fields: [("snoozed_until".to_string(), Value::Int(i64::MAX / 2))].into(),
        },
        Op::Insert {
            model: ModelKind::IssueTrash,
            id: trash.id,
            fields: trash.to_fields(),
        },
        Op::Update {
            model: ModelKind::TeamTriage,
            id: team_triage_id(team),
            fields: [("enabled".to_string(), Value::Bool(false))].into(),
        },
    ];
    for way in ways {
        let answer = socket.transact(vec![way.clone()]).await;
        let ServerMsg::Nack { error, .. } = answer else {
            panic!("{way:?} was accepted");
        };
        assert_eq!(error, sync_server::NOT_ITS_OWN, "{way:?}");
    }
    let q = queue(&rig, &rig.owner, "").await;
    assert_eq!(q["items"].as_array().unwrap().len(), 1, "{q}");
}

/// What a person approves, or undoes, is theirs to decide even though a run carries it out.
#[sqlx::test(migrations = "../../migrations")]
async fn a_person_decides_through_an_approval(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let issue = rig.issues[0];
    in_triage(&rig, issue).await;
    let body = json!({"enabled": true, "confirm_writes": true, "pull_request_access": "members"});
    let (s, j) = rig.put_settings(&rig.owner, body).await;
    assert_eq!(s, 200, "{j}");
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        // Not part of a run, so approving it carries it out at once.
        run: None,
        token: None,
        app_grant: None,
        tool: "move_state".into(),
        input: json!({"issue": "ENG-1", "state": "Done"}),
        model_ref: None,
    };
    let id = call.id;
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    assert!(matches!(state, CallState::Waiting { .. }), "{state:?}");
    let q = queue(&rig, &rig.owner, "").await;
    let items = q["items"].as_array().unwrap();
    let approval = items.iter().find(|i| i["kind"] == "approval").unwrap();
    let asked = json!({"approval": approval["approval"]["id"]});
    let (s, j) = decide(&rig, &asked, json!({"approve": true})).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["call"]["status"], "done", "{id} {j}");
    // Done, so nothing is left in either queue.
    assert_eq!(queue(&rig, &rig.owner, "").await["items"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_person_undoes_an_agents_new_issue_that_waits(pool: PgPool) {
    let rig = rig(pool, 1).await;
    rig.rule("members").await;
    let made = crate::journal::in_a_run(&rig).await;
    let path = format!("/api/v1/issues/ENG-2?workspace={}", rig.ws);
    let (_, filed) = rig.srv.call(Method::GET, &path, Some(&rig.key), None).await;
    in_triage(&rig, text(&filed["id"]).parse().unwrap()).await;

    let (s, j) = rig.undo(&rig.owner, &made).await;
    assert_eq!(s, 200, "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn arguments_are_shown_only_to_who_sees_what_they_are_about(pool: PgPool) {
    let rig = rig(pool, 1).await;
    asks(&rig, 1).await;
    let ann = rig.join("ann@example.test", ROLE_ADMIN).await;
    let q = queue(&rig, &ann, "").await;
    assert_eq!(
        q["items"][0]["approval"]["input"]["comment"], "First.",
        "{q}"
    );

    // An admin outside the team is told that something waits, not what it says.
    rig.remove("ann@example.test", false).await;
    let q = queue(&rig, &ann, "").await;
    let approval = &q["items"][0]["approval"];
    assert_eq!(approval["hidden"], true, "{q}");
    assert!(approval.get("input").is_none(), "{q}");
    assert!(!q.to_string().contains("First."), "{q}");

    // Whoever it is asked of keeps it listed, without the arguments of what they lost sight of.
    let me = sqlx::query_scalar::<_, String>("SELECT email FROM accounts WHERE id = $1")
        .bind(rig.me)
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    rig.remove(&me, false).await;
    let q = queue(&rig, &rig.owner, "").await;
    let approval = &q["items"][0]["approval"];
    assert_eq!(approval["hidden"], false, "{q}");
    assert!(approval.get("input").is_none(), "{q}");
}

/// A run is carried on by the worker: until it has, an approved call is not said to be done.
#[sqlx::test(migrations = "../../migrations")]
async fn an_approved_call_of_a_run_is_not_done_before_the_worker_does_it(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run: Some(rig.a_run(rig.me).await),
        token: None,
        app_grant: None,
        tool: LINK.into(),
        input: json!({"issue": "ENG-1", "pull_request": "acme/app#1", "comment": "First."}),
        model_ref: None,
    };
    let id = call.id;
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    let CallState::Waiting { approval, .. } = state else {
        panic!("{state:?}");
    };
    let asked = json!({"approval": approval});
    let (s, j) = decide(&rig, &asked, json!({"approve": true})).await;
    assert_eq!((s, j), (200, json!({"decided": "taken", "call": null})));
    let status: String = sqlx::query_scalar("SELECT status FROM ai_tool_calls WHERE id = $1")
        .bind(id)
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    assert_eq!(status, "allowed");
    assert!(rig.fake.comments("acme/app", 1).is_empty());
    assert_ne!(decide(&rig, &asked, json!({"approve": true})).await.0, 200);
}
