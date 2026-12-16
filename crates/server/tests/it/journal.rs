//! The journal (TRK-442): who did what, which changes an agent made, and what may be taken back.
use crate::ai::{Rig, rig};

use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, CallState, NewCall};
use sqlx::PgPool;
use tools::Grant;
use uuid::Uuid;

/// A request of the browser app, signed in with `session`.
pub(crate) async fn web(
    rig: &Rig,
    method: Method,
    session: &str,
    path: &str,
    body: Option<J>,
) -> (u16, J) {
    let url = format!("{}/api/web/workspaces/{}{path}", rig.srv.base, rig.ws);
    let mut r = rig
        .srv
        .http
        .request(method, url)
        .header("cookie", format!("tl_session={session}"))
        .header("x-tracklet-web", "1");
    if let Some(body) = body {
        r = r.json(&body);
    }
    let answer = r.send().await.unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap_or(J::Null))
}

pub(crate) async fn journal(rig: &Rig, session: &str, query: &str) -> Vec<J> {
    let path = format!("/journal?{query}");
    let (s, page) = web(rig, Method::GET, session, &path, None).await;
    assert_eq!(s, 200, "{page}");
    page["items"].as_array().unwrap().clone()
}

/// The entry of `kind` whose change is of `field`.
pub(crate) fn entry<'a>(items: &'a [J], kind: &str, field: Option<&str>) -> &'a J {
    items
        .iter()
        .find(|e| e["kind"] == kind && field.is_none_or(|f| e["change"]["field"] == f))
        .unwrap_or_else(|| panic!("no {kind} {field:?} in {items:?}"))
}

async fn take_back(rig: &Rig, session: &str, entry: &J) -> (u16, J) {
    let path = format!("/journal/{}/undo", entry["id"].as_str().unwrap());
    web(rig, Method::POST, session, &path, None).await
}

async fn issue(rig: &Rig) -> J {
    let path = format!("/issues/{}", rig.issues[0]);
    let (s, j) = web(rig, Method::GET, &rig.owner, &path, None).await;
    assert_eq!(s, 200, "{j}");
    j
}

async fn say(rig: &Rig, session: &str, text: &str) {
    let path = format!("/issues/{}/comments", rig.issues[0]);
    let lines = json!([{"kind": "paragraph", "spans": [{"text": text}]}]);
    let (s, j) = web(
        rig,
        Method::POST,
        session,
        &path,
        Some(json!({"lines": lines})),
    )
    .await;
    assert_eq!(s, 200, "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_agents_changes_are_told_apart_and_taken_back_once(pool: PgPool) {
    let rig = rig(pool, 1).await;
    rig.edit(1, json!({"title": "Renamed by the agent"})).await;
    let path = format!("/issues/{}", rig.issues[0]);
    let (s, j) = web(
        &rig,
        Method::PATCH,
        &rig.owner,
        &path,
        Some(json!({"priority": 1})),
    )
    .await;
    assert_eq!(s, 200, "{j}");

    let all = journal(&rig, &rig.owner, "").await;
    let renamed = entry(&all, "change", Some("title"));
    assert_eq!(renamed["actor"]["type"], "agent", "{renamed}");
    assert_eq!(renamed["via"], "agent", "{renamed}");
    assert_eq!(renamed["undo"]["can"], true, "{renamed}");
    let by_hand = entry(&all, "change", Some("priority"));
    assert_eq!(by_hand["actor"]["type"], "person", "{by_hand}");
    assert_eq!(by_hand["via"], J::Null);
    assert_eq!(entry(&all, "created", None)["actor"]["type"], "agent");

    let agents = journal(&rig, &rig.owner, "who=agents").await;
    assert!(agents.iter().all(|e| e["actor"]["type"] == "agent"));
    assert_eq!(agents.len(), 2, "{agents:?}");
    let people = journal(&rig, &rig.owner, "who=people&mine=true").await;
    assert_eq!(people.len(), 1, "{people:?}");

    // One line a page gives every line once.
    let mut seen = vec![];
    let mut query = "limit=1".to_string();
    loop {
        let path = format!("/journal?{query}");
        let (_, page) = web(&rig, Method::GET, &rig.owner, &path, None).await;
        seen.extend(page["items"].as_array().unwrap().iter().cloned());
        match page["next_cursor"].as_str() {
            Some(next) => query = format!("limit=1&cursor={next}"),
            None => break,
        }
        assert!(seen.len() <= all.len(), "{seen:?}");
    }
    let ids = |v: &[J]| v.iter().map(|e| e["id"].clone()).collect::<Vec<_>>();
    assert_eq!(ids(&seen), ids(&all));

    // Not with a key: taking back is a person's.
    assert_eq!(take_back(&rig, &rig.key, renamed).await.0, 401);
    let (s, j) = take_back(&rig, &rig.owner, renamed).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(issue(&rig).await["issue"]["title"], "Issue 1");
    let (s, j) = take_back(&rig, &rig.owner, renamed).await;
    assert_eq!((s, j["why"].as_str()), (409, Some("changed_since")), "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn nothing_is_taken_back_over_someone_elses_work(pool: PgPool) {
    let rig = rig(pool, 1).await;
    rig.edit(1, json!({"title": "Renamed by the agent"})).await;
    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;

    // Not someone else's agent's issue.
    let all = journal(&rig, &bob, "").await;
    let created = entry(&all, "created", None);
    assert_eq!(created["via"], J::Null, "{created}");
    let (s, j) = take_back(&rig, &bob, created).await;
    assert_eq!((s, j["why"].as_str()), (403, Some("no_right")), "{j}");

    say(&rig, &bob, "I am on it").await;
    let all = journal(&rig, &rig.owner, "").await;
    for (kind, field, why) in [
        ("change", Some("title"), "touched_by_others"),
        ("created", None, "touched_by_others"),
        ("comment", None, "not_reversible"),
    ] {
        let line = entry(&all, kind, field);
        assert_eq!(line["undo"]["why"], why, "{line}");
        let (s, j) = take_back(&rig, &rig.owner, line).await;
        assert_eq!((s, j["why"].as_str()), (409, Some(why)), "{j}");
        assert_eq!(j["issue"]["identifier"], "ENG-1", "{j}");
    }
    assert_eq!(issue(&rig).await["issue"]["title"], "Renamed by the agent");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_agents_change_is_undone_by_its_person_or_an_admin_only(pool: PgPool) {
    let rig = rig(pool, 1).await;
    rig.edit(1, json!({"title": "Renamed by the agent"})).await;
    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;
    let cleo = rig.join("cleo@example.test", ROLE_ADMIN).await;

    let all = journal(&rig, &bob, "").await;
    let renamed = entry(&all, "change", Some("title"));
    assert_eq!(renamed["undo"]["can"], false, "{renamed}");
    assert_eq!(renamed["undo"]["why"], "no_right", "{renamed}");
    let (s, j) = take_back(&rig, &bob, renamed).await;
    assert_eq!((s, j["why"].as_str()), (403, Some("no_right")), "{j}");
    assert_eq!(issue(&rig).await["issue"]["title"], "Renamed by the agent");

    let (s, j) = take_back(&rig, &cleo, renamed).await;
    assert_eq!(s, 200, "{j}");
    assert_ne!(issue(&rig).await["issue"]["title"], "Renamed by the agent");
}

/// The id of a done `create_issue` call of a run of the owner.
pub(crate) async fn in_a_run(rig: &Rig) -> J {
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
        tool: "create_issue".into(),
        input: json!({"team": "ENG", "title": "Made in a run"}),
        model_ref: None,
    };
    let id = call.id;
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    assert!(matches!(state, CallState::Done { .. }), "{state:?}");
    json!(id)
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_agents_new_issue_goes_to_the_trash_only_untouched(pool: PgPool) {
    let rig = rig(pool, 1).await;
    // Two issues made by the in-app agent, as a run makes them.
    rig.rule("members").await;
    let made = in_a_run(&rig).await;
    in_a_run(&rig).await;

    let bob = rig.join("bob@example.test", ROLE_MEMBER).await;
    let path = "/issues/ENG-2/comments";
    let lines = json!({"lines": [{"kind": "paragraph", "spans": [{"text": "Mine now"}]}]});
    let (s, j) = web(&rig, Method::POST, &bob, path, Some(lines)).await;
    assert_eq!(s, 200, "{j}");
    let (s, j) = rig.undo(&rig.owner, &made).await;
    assert_eq!(s, 409, "{j}");

    let all = journal(&rig, &rig.owner, "who=agents").await;
    let untouched = all
        .iter()
        .find(|e| e["kind"] == "created" && e["issue"]["identifier"] == "ENG-3")
        .unwrap();
    let (s, j) = take_back(&rig, &rig.owner, untouched).await;
    assert_eq!(s, 200, "{j}");
    let all = journal(&rig, &rig.owner, "").await;
    assert!(all.iter().all(|e| e["issue"]["identifier"] != "ENG-3"));
    assert_eq!(take_back(&rig, &rig.owner, untouched).await.0, 404);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_linked_pull_request_is_an_agents_line(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let done = rig.link(1, 1).await;
    assert_eq!(done["status"], "done", "{done}");
    let agents = journal(&rig, &rig.owner, "who=agents").await;
    let linked = entry(&agents, "change", Some(GIT_HISTORY_FIELD));
    assert_eq!(linked["undo"]["why"], "not_reversible", "{linked}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_reader_is_told_only_about_issues_they_may_read(pool: PgPool) {
    let mut rig = rig(pool, 1).await;
    let made = json!({"name": "Ops", "key": "OPS"});
    let (s, j) = web(&rig, Method::POST, &rig.owner, "/teams", Some(made)).await;
    assert_eq!(s, 200, "{j}");
    let (_, teams) = rig
        .srv
        .call(
            Method::GET,
            &format!("/api/v1/teams?workspace={}", rig.ws),
            Some(&rig.key),
            None,
        )
        .await;
    let ops = teams["teams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "OPS")
        .map(|t| t["id"].as_str().unwrap().parse::<Uuid>().unwrap())
        .expect("the Ops team");
    rig.team = ops.to_string();
    let guest = rig.join("gil@example.test", ROLE_GUEST).await;

    let seen = journal(&rig, &guest, "").await;
    assert!(seen.is_empty(), "{seen:?}");
    let all = journal(&rig, &rig.owner, "").await;
    let (s, j) = take_back(&rig, &guest, entry(&all, "created", None)).await;
    assert_eq!(s, 404, "{j}");
}
