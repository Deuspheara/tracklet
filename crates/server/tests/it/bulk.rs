//! One change to many issues (TRK-206), end to end over `POST /api/v1/issues/bulk`: picked by the
//! search filters, a list or a saved view; a dry run that writes nothing; each issue checked and
//! resolved in its own team, failing alone; at most 100, never cut short; chunked writes recorded
//! with their change origin.
use crate::support;

use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{Mailbox, Srv, server, text};
use sync_server::testkit::system_ctx;
use sync_server::transaction;
use uuid::Uuid;

struct Acme {
    srv: Srv,
    mail: Mailbox,
    owner: String,
    me: Uuid,
    ws: Uuid,
    eng: Uuid,
    ops: Uuid,
    /// An agent's API token.
    agent: String,
}

async fn acme(pool: PgPool) -> Acme {
    let (srv, mail) = server(pool, |_| {}).await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let (_, me) = srv.call(Method::GET, "/me", Some(&owner), None).await;
    let me: Uuid = text(&me["id"]).parse().unwrap();
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let eng: Uuid = text(&ws["team_id"]).parse().unwrap();
    let ws: Uuid = text(&ws["id"]).parse().unwrap();
    let made = srv
        .http
        .post(format!("{}/api/web/workspaces/{ws}/teams", srv.base))
        .header("cookie", format!("tl_session={owner}"))
        .header("x-tracklet-web", "1")
        .json(&json!({"name": "Ops", "key": "OPS"}))
        .send()
        .await
        .unwrap();
    assert_eq!(made.status(), 200);
    let (_, teams) = srv
        .call(
            Method::GET,
            &format!("/api/v1/teams?workspace={ws}"),
            Some(&owner),
            None,
        )
        .await;
    let ops: Uuid = teams["teams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "OPS")
        .map(|t| text(&t["id"]).parse().unwrap())
        .expect("the Ops team");
    let (_, agent) = server::operator::agent_token(&srv.state, "acme", "Triage bot")
        .await
        .unwrap();
    Acme {
        srv,
        mail,
        owner,
        me,
        ws,
        eng,
        ops,
        agent,
    }
}

impl Acme {
    async fn issue(&self, team: &str, title: &str) -> String {
        let body = json!({"workspace": self.ws, "team": team, "title": title});
        let (s, j) = self
            .srv
            .call(
                Method::POST,
                "/api/v1/issues",
                Some(&self.owner),
                Some(body),
            )
            .await;
        assert_eq!(s, 200, "{j}");
        text(&j["identifier"])
    }

    async fn bulk(&self, token: &str, mut body: J) -> (u16, J) {
        body["workspace"] = json!(self.ws);
        self.srv
            .call(Method::POST, "/api/v1/issues/bulk", Some(token), Some(body))
            .await
    }

    async fn ok(&self, body: J) -> J {
        let (s, j) = self.bulk(&self.owner.clone(), body).await;
        assert_eq!(s, 200, "{j}");
        j
    }

    async fn get(&self, id: &str) -> J {
        let path = format!("/api/v1/issues/{id}?workspace={}", self.ws);
        let (s, j) = self
            .srv
            .call(Method::GET, &path, Some(&self.owner), None)
            .await;
        assert_eq!(s, 200, "{j}");
        j
    }

    /// A label of `team` only, made as the system.
    async fn team_label(&self, team: Uuid, name: &str) -> Uuid {
        let id = Uuid::now_v7();
        let label = Label {
            id,
            team_id: Some(team),
            name: name.into(),
            color: "#5b6ee1".into(),
        };
        let op = Op::Insert {
            model: ModelKind::Label,
            id,
            fields: label.to_fields(),
        };
        let r = self
            .srv
            .state
            .engine
            .mutate(&system_ctx(self.ws, self.me), transaction(vec![op]))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        id
    }

    /// Writes recorded as made by an API token, settled.
    async fn origins(&self) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM change_origins WHERE workspace_id = $1 AND sync_id IS NOT NULL",
        )
        .bind(self.ws)
        .fetch_one(&self.srv.state.pg)
        .await
        .unwrap()
    }
}

fn names(j: &J) -> Vec<String> {
    let mut out: Vec<String> = j.as_array().unwrap().iter().map(text).collect();
    out.sort();
    out
}

fn label_names(issue: &J) -> Vec<String> {
    let mut out: Vec<String> = issue["labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().map_or_else(|| text(l), str::to_string))
        .collect();
    out.sort();
    out
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_filter_picks_the_issues_and_each_is_changed_in_its_own_team(pool: PgPool) {
    let a = acme(pool).await;
    for n in 1..=3 {
        a.issue("ENG", &format!("Login bug {n}")).await;
    }
    for n in 1..=2 {
        a.issue("OPS", &format!("Login outage {n}")).await;
    }
    a.issue("ENG", "Unrelated").await;
    let (s, j) = a
        .srv
        .call(
            Method::POST,
            "/api/v1/labels/new",
            Some(&a.owner),
            Some(json!({"workspace": a.ws, "name": "Bug"})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    let me = a.me.to_string();
    let login = json!({"q": "login"});

    // A dry run says what would change, and changes nothing.
    let change = json!({"assignee_id": me, "add_labels": ["Bug"], "state": "In Progress"});
    let dry = a
        .ok(json!({"filter": login, "patch": change, "dry_run": true}))
        .await;
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["matched"], 5, "{dry}");
    assert_eq!(
        names(&dry["updated"]),
        ["ENG-1", "ENG-2", "ENG-3", "OPS-1", "OPS-2"]
    );
    assert_eq!(dry["failed"], json!([]));
    let first = &dry["issues"][0];
    assert_eq!(
        first["changes"],
        json!(["assignee_id", "label_ids", "state_id"]),
        "{dry}"
    );
    assert!(a.get("ENG-1").await["assignee_id"].is_null(), "dry run");

    // The count changed since the dry run: nothing is written.
    let (s, j) = a
        .bulk(
            &a.owner,
            json!({"filter": login, "patch": change, "expect": 4}),
        )
        .await;
    assert_eq!(s, 409, "{j}");
    assert!(a.get("ENG-1").await["assignee_id"].is_null());

    // Applied: the state is each team's own "In Progress".
    let done = a
        .ok(json!({"filter": login, "patch": change, "expect": 5}))
        .await;
    assert_eq!(done["dry_run"], false);
    assert_eq!(names(&done["updated"]).len(), 5, "{done}");
    assert!(done.get("issues").is_none());
    for id in ["ENG-2", "OPS-1"] {
        let issue = a.get(id).await;
        assert_eq!(text(&issue["assignee_id"]), me, "{issue}");
        assert_eq!(label_names(&issue), ["Bug"], "{issue}");
        assert_eq!(issue["state"]["name"], "In Progress");
    }
    assert!(a.get("ENG-4").await["assignee_id"].is_null(), "not picked");
    // Again: nothing left to change.
    let again = a.ok(json!({"filter": login, "patch": change})).await;
    assert_eq!(names(&again["unchanged"]).len(), 5, "{again}");
    assert_eq!(again["updated"], json!([]));

    // A label of one team: the other team's issues fail, alone.
    a.team_label(a.ops, "Pager").await;
    let only_ops = json!({"filter": login, "patch": {"add_labels": ["Pager"]}});
    let j = a.ok(only_ops).await;
    assert_eq!(names(&j["updated"]), ["OPS-1", "OPS-2"], "{j}");
    let failed: Vec<(String, String)> = j["failed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (text(&f["issue"]), text(&f["error"])))
        .collect();
    assert_eq!(failed.len(), 3, "{j}");
    assert!(
        failed
            .iter()
            .all(|(i, e)| i.starts_with("ENG-") && e.contains("Pager"))
    );
    assert_eq!(label_names(&a.get("OPS-2").await), ["Bug", "Pager"]);
    assert_eq!(label_names(&a.get("ENG-2").await), ["Bug"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_refused_issue_fails_alone_and_the_rest_is_written(pool: PgPool) {
    let a = acme(pool).await;
    a.issue("ENG", "One").await;
    a.issue("OPS", "Two").await;
    let pager = a.team_label(a.ops, "Pager").await;
    // Passed as ids, the label is only refused by the sync engine, for the Eng issue: the
    // transaction of the two is refused, then each is written alone.
    let j = a
        .ok(json!({
            "issues": ["ENG-1", "OPS-1", "ENG-1", "NOPE-9"],
            "patch": {"label_ids": [pager]},
        }))
        .await;
    assert_eq!(j["matched"], 3, "{j}");
    assert_eq!(names(&j["updated"]), ["OPS-1"], "{j}");
    let failed = j["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 2, "{j}");
    assert_eq!(failed[0]["issue"], "NOPE-9");
    assert_eq!(failed[0]["error"], "issue not found");
    assert_eq!(failed[1]["issue"], "ENG-1");
    assert!(text(&failed[1]["error"]).contains("different team"), "{j}");
    assert_eq!(label_names(&a.get("OPS-1").await), ["Pager"]);
    assert_eq!(label_names(&a.get("ENG-1").await), Vec::<String>::new());

    // A guest may read but change nothing: every issue fails, none is written.
    let path = format!("/workspaces/{}/invitations", a.ws);
    let body = json!({"email": "gil@example.test", "role": ROLE_GUEST, "team_id": a.eng});
    let (s, j) = a
        .srv
        .call(Method::POST, &path, Some(&a.owner), Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let secret = a.mail.next().await.token("inv_");
    let guest = a.srv.sign_in(&a.mail, "gil@example.test").await;
    let (s, j) = a
        .srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&guest),
            Some(json!({"token": secret})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    let (s, j) = a
        .bulk(
            &guest,
            json!({"issues": ["ENG-1"], "patch": {"priority": 1}}),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["updated"], json!([]));
    assert!(
        text(&j["failed"][0]["error"]).starts_with("not allowed"),
        "{j}"
    );
    assert_eq!(a.get("ENG-1").await["priority"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_a_bulk_update_refuses(pool: PgPool) {
    let a = acme(pool).await;
    a.issue("ENG", "One").await;
    let refused = [
        (
            json!({"filter": {"q": "one"}, "issues": ["ENG-1"], "patch": {"priority": 1}}),
            "exactly one",
        ),
        (json!({"patch": {"priority": 1}}), "exactly one"),
        (json!({"filter": {}, "patch": {"priority": 1}}), "empty"),
        (
            json!({"filter": {"open": false}, "patch": {"priority": 1}}),
            "empty",
        ),
        (json!({"issues": ["ENG-1"], "patch": {}}), "changes nothing"),
        (
            json!({"issues": ["ENG-1"], "patch": {"title": "Same"}}),
            "title and description",
        ),
        (
            json!({"issues": ["ENG-1"], "patch": {"description": "x"}}),
            "title and description",
        ),
        (
            json!({"filter": {"team": "NOPE"}, "patch": {"priority": 1}}),
            "unknown team",
        ),
        (json!({"issues": [], "patch": {"priority": 1}}), "empty"),
    ];
    for (body, why) in refused {
        let (s, j) = a.bulk(&a.owner, body.clone()).await;
        assert_eq!(s, 400, "{body}: {j}");
        assert!(text(&j["error"]).contains(why), "{body}: {j}");
    }
    let (s, _) = a
        .bulk(
            &a.owner,
            json!({"issues": ["ENG-1"], "patch": {"priority": 1}, "typo": true}),
        )
        .await;
    assert_eq!(s, 422, "an unknown field is refused");
    let (s, _) = a
        .bulk(
            &a.owner,
            json!({"view": "No such view", "patch": {"priority": 1}}),
        )
        .await;
    assert_eq!(s, 404);
    assert_eq!(a.get("ENG-1").await["priority"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn at_most_a_hundred_and_written_in_chunks_with_their_origin(pool: PgPool) {
    let a = acme(pool).await;
    for n in 1..=101 {
        a.issue("ENG", &format!("Chore {n}")).await;
    }
    let chores = json!({"q": "chore"});
    let (s, j) = a
        .bulk(
            &a.owner,
            json!({"filter": chores, "patch": {"priority": 4}}),
        )
        .await;
    assert_eq!(s, 400, "{j}");
    assert!(text(&j["error"]).contains("101 issues match, at most 100"));
    let dry = a
        .ok(json!({"filter": chores, "patch": {"priority": 4}, "dry_run": true}))
        .await;
    assert_eq!(dry["matched"], 101);
    assert_eq!(dry["issues"].as_array().unwrap().len(), 100);
    assert!(text(&dry["over_cap"]).contains("narrow the filter"));
    assert_eq!(a.get("ENG-1").await["priority"], 0, "nothing written");

    // 60 issues by an agent: three transactions of at most 25, each recorded as its own.
    let before = a.origins().await;
    let sixty: Vec<String> = (1..=60).map(|n| format!("ENG-{n}")).collect();
    let (s, j) = a
        .bulk(
            &a.agent.clone(),
            json!({"issues": sixty, "patch": {"priority": 4}}),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["updated"].as_array().unwrap().len(), 60, "{j}");
    assert_eq!(a.origins().await - before, 3);
    assert_eq!(a.get("ENG-60").await["priority"], 4);
    assert_eq!(a.get("ENG-61").await["priority"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_view_picks_what_it_shows_in_the_web_app(pool: PgPool) {
    let a = acme(pool).await;
    for title in ["Crash", "Slow", "Typo"] {
        a.issue("ENG", title).await;
    }
    a.issue("OPS", "Crash in ops").await;
    let (s, j) = a
        .srv
        .call(
            Method::POST,
            "/api/v1/labels/new",
            Some(&a.owner),
            Some(json!({"workspace": a.ws, "name": "Bug"})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    for id in ["ENG-1", "ENG-2", "OPS-1"] {
        let body = json!({"workspace": a.ws, "add_labels": ["Bug"]});
        let path = format!("/api/v1/issues/{id}");
        let (s, j) = a
            .srv
            .call(Method::PATCH, &path, Some(&a.owner), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
    }
    // ENG-1 blocks ENG-3: a condition only the full view filter knows.
    let body = json!({"workspace": a.ws, "kind": "blocks", "other": "ENG-3"});
    let (s, j) = a
        .srv
        .call(
            Method::POST,
            "/api/v1/issues/ENG-1/relations",
            Some(&a.owner),
            Some(body),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    // Eng's bugs that block nothing.
    let view = json!({
        "workspace": a.ws, "name": "Open bugs", "team": "ENG",
        "conditions": [
            {"field": "label", "values": ["Bug"]},
            {"field": "relation", "op": "is_not", "values": ["blocking"]},
        ],
    });
    let (s, j) = a
        .srv
        .call(Method::POST, "/api/v1/views", Some(&a.owner), Some(view))
        .await;
    assert_eq!(s, 200, "{j}");
    let dry = a
        .ok(json!({"view": "Open bugs", "patch": {"priority": 2}, "dry_run": true}))
        .await;
    assert_eq!(names(&dry["updated"]), ["ENG-2"], "{dry}");
    let done = a
        .ok(json!({"view": "Open bugs", "patch": {"priority": 2}, "expect": 1}))
        .await;
    assert_eq!(names(&done["updated"]), ["ENG-2"], "{done}");
    assert_eq!(a.get("ENG-2").await["priority"], 2);
    assert_eq!(a.get("ENG-1").await["priority"], 0);
    assert_eq!(a.get("OPS-1").await["priority"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_view_with_a_nested_any_group_picks_as_many_as_the_web_list_shows(pool: PgPool) {
    let a = acme(pool).await;
    for title in ["Urgent one", "Bug one", "Both", "Neither", "Done bug"] {
        a.issue("ENG", title).await;
    }
    a.issue("OPS", "Urgent elsewhere").await;
    let (s, j) = a
        .srv
        .call(
            Method::POST,
            "/api/v1/labels/new",
            Some(&a.owner),
            Some(json!({"workspace": a.ws, "name": "Bug"})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    let bug = text(&j["id"]);
    let patch = |id: &'static str, body: J| {
        let a = &a;
        async move {
            let mut body = body;
            body["workspace"] = json!(a.ws);
            let path = format!("/api/v1/issues/{id}");
            let (s, j) = a
                .srv
                .call(Method::PATCH, &path, Some(&a.owner), Some(body))
                .await;
            assert_eq!(s, 200, "{j}");
        }
    };
    patch("ENG-1", json!({"priority": 1})).await;
    patch("ENG-2", json!({"add_labels": ["Bug"]})).await;
    patch("ENG-3", json!({"priority": 1, "add_labels": ["Bug"]})).await;
    patch("ENG-5", json!({"add_labels": ["Bug"], "state": "Done"})).await;
    patch("OPS-1", json!({"priority": 1})).await;

    // Eng's issues that are urgent or bugs (a nested "any" group), finished ones hidden; the
    // public API cannot make nested groups, the apps can.
    let filter = json!({
        "clauses": [],
        "any": false,
        "groups": [{
            "clauses": [
                {"f": "priority", "o": "is", "v": [1]},
                {"f": "label", "o": "is", "v": [bug]},
            ],
            "any": true,
            "groups": [],
        }],
        "display": {"completed": "None"},
    })
    .to_string();
    let id = Uuid::now_v7();
    let row = View {
        id,
        owner_id: a.me,
        team_id: Some(a.eng),
        name: "Urgent or bug".into(),
        filter: filter.clone(),
        shared: true,
    };
    let op = Op::Insert {
        model: ModelKind::View,
        id,
        fields: row.to_fields(),
    };
    let r = a
        .srv
        .state
        .engine
        .mutate(&system_ctx(a.ws, a.me), transaction(vec![op]))
        .await
        .unwrap();
    assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");

    // What the web app lists for that view.
    let display = json!({"completed": "None"}).to_string();
    let listed: J = a
        .srv
        .http
        .get(format!("{}/api/web/workspaces/{}/issues", a.srv.base, a.ws))
        .query(&[
            ("team", a.eng.to_string()),
            ("filter", filter),
            ("display", display),
        ])
        .header("cookie", format!("tl_session={}", a.owner))
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let dry = a
        .ok(json!({"view": "Urgent or bug", "patch": {"priority": 2}, "dry_run": true}))
        .await;
    assert_eq!(dry["matched"], listed["total"], "{dry} {listed}");
    assert_eq!(names(&dry["updated"]), ["ENG-1", "ENG-2", "ENG-3"], "{dry}");
}
