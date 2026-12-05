//! The planning tools end to end (`/mcp`, real axum + Postgres): saved views, dashboards,
//! documents, cycles, milestones, initiatives and the planning fields of issues. What a view
//! stores is read back by the browser app's own API.
use crate::support;

use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::Srv;

/// An agent of a fresh workspace, and the owner who made it.
struct Agent {
    srv: Srv,
    token: String,
    owner: String,
    workspace: String,
}

async fn agent(pool: PgPool) -> Agent {
    let (srv, _) = support::server(pool, |c| {
        c.dev_auth = true;
        c.rate_limit_per_sec = 10_000.0;
    })
    .await;
    let mut agent = Agent {
        srv,
        token: String::new(),
        owner: String::new(),
        workspace: String::new(),
    };
    let login = agent
        .post(
            "/auth/dev-login",
            "",
            json!({"email": "owner@example.test"}),
        )
        .await;
    agent.owner = login["session_token"].as_str().unwrap().to_string();
    let owner = agent.owner.clone();
    let ws = agent
        .post(
            "/workspaces",
            &owner,
            json!({"name": "HQ", "slug": "hq-plan", "team_key": "TRK", "team_name": "Tracklet"}),
        )
        .await;
    agent.workspace = ws["id"].as_str().unwrap().to_string();
    let made = agent
        .post(
            &format!("/workspaces/{}/agents", agent.workspace),
            &owner,
            json!({"name": "Claude", "team_ids": [ws["team_id"]]}),
        )
        .await;
    agent.token = made["token"].as_str().unwrap().to_string();
    agent
}

impl Agent {
    async fn post(&self, path: &str, token: &str, body: J) -> J {
        let response = self
            .srv
            .http
            .post(format!("{}{path}", self.srv.base))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = response.status();
        let j: J = response.json().await.unwrap_or(J::Null);
        assert!(status.is_success(), "{path}: {status} {j}");
        j
    }

    async fn rpc(&self, name: &str, arguments: J) -> J {
        let response = self
            .srv
            .http
            .post(format!("{}/mcp", self.srv.base))
            .bearer_auth(&self.token)
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-06-18")
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                          "params": {"name": name, "arguments": arguments}}))
            .send()
            .await
            .unwrap();
        response.json().await.unwrap()
    }

    /// The text of a tool's result, as JSON.
    async fn tool(&self, name: &str, arguments: J) -> J {
        let r = self.rpc(name, arguments).await;
        assert!(r.get("error").is_none(), "{name}: {r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap_or("");
        serde_json::from_str(text).unwrap_or_else(|_| json!(text))
    }

    /// Why a tool call was refused.
    async fn refused(&self, name: &str, arguments: J) -> String {
        let r = self.rpc(name, arguments).await;
        r["error"]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("{name} was accepted: {r}"))
            .to_string()
    }

    /// What the owner's browser app reads at `path` of the workspace.
    async fn browser(&self, path: &str) -> J {
        let response = self
            .srv
            .http
            .get(format!(
                "{}/api/web/workspaces/{}{path}",
                self.srv.base, self.workspace
            ))
            .header("cookie", format!("tl_session={}", self.owner))
            .header("x-tracklet-web", "1")
            .send()
            .await
            .unwrap();
        let status = response.status();
        let j: J = response.json().await.unwrap_or(J::Null);
        assert!(status.is_success(), "{path}: {status} {j}");
        j
    }
}

fn encoded(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn views_and_dashboards_are_made_by_name_and_the_app_reads_them(pool: PgPool) {
    let a = agent(pool).await;
    a.tool("create_label", json!({"name": "Bug"})).await;
    a.tool("create_project", json!({"name": "Web app", "team": "TRK"}))
        .await;
    for (title, priority, labels) in [
        ("Broken login", 1, json!(["Bug"])),
        ("Slow board", 3, json!(["Bug"])),
        ("New sidebar", 2, json!([])),
    ] {
        a.tool(
            "create_issue",
            json!({"team": "TRK", "title": title, "priority": priority, "labels": labels,
                   "project": "Web app"}),
        )
        .await;
    }
    a.tool("move_state", json!({"issue": "TRK-2", "state": "Done"}))
        .await;

    let view = a
        .tool(
            "create_view",
            json!({"name": "Open bugs", "team": "TRK", "conditions": [
                       {"field": "label", "op": "any", "values": ["bug"]},
                       {"field": "status", "values": ["backlog", "todo", "started"]}],
                   "group_by": "priority", "layout": "board"}),
        )
        .await;
    assert_eq!(view["shared"], json!(true), "{view}");
    assert_eq!(
        view["conditions"][0],
        json!({"field": "label", "op": "any", "values": ["Bug"]})
    );
    assert_eq!(view["conditions"][1]["values"][2], "started");
    assert_eq!(
        (&view["group_by"], &view["layout"], &view["order_by"]),
        (&json!("priority"), &json!("board"), &json!("priority"))
    );

    // The stored form is the app's: its list narrows to the one open bug.
    let stored = a.browser("/records/view").await;
    let filter = stored["rows"][0]["filter"]
        .as_str()
        .unwrap_or_else(|| panic!("{stored}"))
        .to_string();
    let listed = a
        .browser(&format!("/issues?filter={}", encoded(&filter)))
        .await;
    assert_eq!(listed["total"], 1, "{listed}");
    assert_eq!(listed["items"][0]["title"], "Broken login");
    let parsed: J = serde_json::from_str(&filter).unwrap();
    assert_eq!(parsed["display"]["grouping"], "Priority");
    assert_eq!(parsed["display"]["board"], true);

    // A change of layout keeps the conditions.
    let changed = a
        .tool(
            "update_view",
            json!({"view": "Open bugs", "layout": "list", "order_by": "created"}),
        )
        .await;
    assert_eq!(changed["conditions"].as_array().unwrap().len(), 2);
    assert_eq!(
        (&changed["group_by"], &changed["layout"]),
        (&json!("priority"), &json!("list"))
    );

    let dashboard = a
        .tool(
            "create_dashboard",
            json!({"name": "Health", "tiles": [
                {"kind": "number", "view": "Open bugs"},
                {"slice": "assignee", "segment": "status", "team": "TRK"},
                {"kind": "columns", "measure": "cycle_time", "slice": "priority",
                 "project": "web app"}]}),
        )
        .await;
    assert_eq!(dashboard["tiles"][0]["view"], "Open bugs", "{dashboard}");
    assert_eq!(dashboard["tiles"][1]["team"], "TRK");
    assert_eq!(dashboard["tiles"][2]["project"], "Web app");
    let rows = a.browser("/records/dashboard").await;
    let tiles: J = serde_json::from_str(rows["rows"][0]["tiles"].as_str().unwrap()).unwrap();
    assert_eq!(
        tiles[0],
        json!({"kind": "number", "scope": {"view": view["id"]}, "measure": "count",
               "slice": "status", "segment": null})
    );
    assert_eq!(tiles[2]["measure"], "cycle_time");

    let why = a
        .refused(
            "update_dashboard",
            json!({"dashboard": "Health", "tiles": [{"slice": "mood"}]}),
        )
        .await;
    assert!(why.contains("slice must be one of"), "{why}");
    let why = a
        .refused(
            "create_view",
            json!({"name": "x", "conditions": [{"field": "colour", "values": ["red"]}]}),
        )
        .await;
    assert!(why.contains("unknown field"), "{why}");
    a.tool(
        "create_view",
        json!({"name": "Mine", "shared": false, "conditions": []}),
    )
    .await;
    let why = a
        .refused(
            "create_dashboard",
            json!({"name": "x", "tiles": [{"view": "Mine"}]}),
        )
        .await;
    assert!(why.contains("shared view"), "{why}");

    // Without charts, the app's four.
    let plain = a.tool("create_dashboard", json!({"name": "Start"})).await;
    assert_eq!(plain["tiles"].as_array().unwrap().len(), 4);
    a.tool("delete_dashboard", json!({"dashboard": "Start"}))
        .await;
    let left = a.tool("list_dashboards", json!({})).await;
    assert_eq!(left["dashboards"].as_array().unwrap().len(), 1);
    a.tool("delete_view", json!({"view": "Mine"})).await;
    let left = a.tool("list_views", json!({})).await;
    assert_eq!(left["views"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn documents_are_written_changed_and_put_away(pool: PgPool) {
    let a = agent(pool).await;
    a.tool("create_project", json!({"name": "Web app", "team": "TRK"}))
        .await;
    let made = a
        .tool(
            "create_document",
            json!({"title": "How we ship", "project": "Web app",
                   "content": "## Steps\n\n1. Test\n2. Deploy"}),
        )
        .await;
    assert_eq!(made["team"], "TRK", "the project's team: {made}");
    assert_eq!(made["content"], "## Steps\n\n1. Test\n2. Deploy");
    let changed = a
        .tool(
            "update_document",
            json!({"document": "how we ship", "content": "## Steps\n\n1. Test\n2. Back up"}),
        )
        .await;
    assert_eq!(changed["content"], "## Steps\n\n1. Test\n2. Back up");
    let found = a.tool("list_documents", json!({"query": "back up"})).await;
    assert_eq!(found["documents"][0]["title"], "How we ship", "{found}");
    assert!(found["documents"][0].get("content").is_none());

    let away = a
        .tool("archive_document", json!({"document": "How we ship"}))
        .await;
    assert_eq!(away["archived"], json!(true));
    let none = a.tool("list_documents", json!({})).await;
    assert_eq!(none["documents"], json!([]));
    let back = a
        .tool(
            "archive_document",
            json!({"document": made["id"], "restore": true}),
        )
        .await;
    assert_eq!(back["archived"], json!(false));
    let read = a
        .tool("get_document", json!({"document": "How we ship"}))
        .await;
    assert_eq!(read["project"], "Web app");
}

#[sqlx::test(migrations = "../../migrations")]
async fn cycles_and_issues_are_planned_and_replanned(pool: PgPool) {
    let a = agent(pool).await;
    for title in ["Parent", "Child"] {
        a.tool("create_issue", json!({"team": "TRK", "title": title}))
            .await;
    }
    let cycle = a
        .tool(
            "create_cycle",
            json!({"team": "TRK", "name": "Sprint", "description": "Ship the board",
                   "starts": "2030-01-07", "ends": "2030-01-20"}),
        )
        .await;
    assert_eq!(cycle["description"], "Ship the board", "{cycle}");
    let planned = a
        .tool(
            "update_issue",
            json!({"issue": "TRK-2", "cycle": "Sprint", "estimate": 3,
                   "due_date": "2030-01-18", "parent": "TRK-1"}),
        )
        .await;
    assert_eq!(planned["cycle"]["name"], "Sprint", "{planned}");
    assert_eq!(
        (
            &planned["estimate"],
            &planned["due_date"],
            &planned["parent"]
        ),
        (&json!(3), &json!("2030-01-18"), &json!("TRK-1"))
    );
    let why = a
        .refused("update_issue", json!({"issue": "TRK-1", "parent": "TRK-2"}))
        .await;
    assert!(why.contains("own ancestor"), "{why}");

    // The short form, narrowed to the cycle.
    let found = a.tool("search_issues", json!({"cycle": "Sprint"})).await;
    assert_eq!(found["total"], 1, "{found}");
    assert_eq!(found["issues"][0]["state"], "Todo");
    assert!(found["issues"][0].get("description").is_none());
    let outside = a.tool("search_issues", json!({"cycle": "none"})).await;
    assert_eq!(outside["issues"][0]["identifier"], "TRK-1");

    let cleared = a
        .tool(
            "update_issue",
            json!({"issue": "TRK-2", "estimate": "none", "due_date": "none",
                   "parent": "none", "assignee_id": "none"}),
        )
        .await;
    for field in ["estimate", "due_date", "parent", "assignee"] {
        assert!(cleared[field].is_null(), "{field}: {cleared}");
    }

    let moved = a
        .tool(
            "update_cycle",
            json!({"cycle": cycle["id"], "ends": "2030-01-27", "name": "Sprint 1",
                   "description": "Ship it"}),
        )
        .await;
    assert_eq!(
        (&moved["name"], &moved["ends"], &moved["description"]),
        (&json!("Sprint 1"), &json!("2030-01-27"), &json!("Ship it"))
    );
    a.tool(
        "create_cycle",
        json!({"team": "TRK", "starts": "2030-02-01", "ends": "2030-02-14"}),
    )
    .await;
    let why = a
        .refused(
            "update_cycle",
            json!({"cycle": cycle["id"], "ends": "2030-02-02"}),
        )
        .await;
    assert!(why.contains("overlaps"), "{why}");
    a.tool("delete_cycle", json!({"cycle": "Sprint 1"})).await;
    let issue = a.tool("get_issue", json!({"issue": "TRK-2"})).await;
    assert!(issue["cycle_id"].is_null(), "{issue}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn assigning_none_unassigns(pool: PgPool) {
    let a = agent(pool).await;
    let made = a
        .tool("create_issue", json!({"team": "TRK", "title": "Mine"}))
        .await;
    assert!(made["assignee_id"].is_null());
    let me = a.tool("create_view", json!({"name": "probe"})).await;
    assert_eq!(me["owner"], "Claude");
    a.tool("create_project", json!({"name": "P"})).await;
    let led = a
        .tool("update_project", json!({"project": "P", "lead_id": "me"}))
        .await;
    assert_eq!(led["lead"], "Claude", "{led}");
    let rows = a.browser("/records/project").await;
    let lead = rows["rows"][0]["lead_id"].clone();
    let assigned = a
        .tool(
            "update_issue",
            json!({"issue": "TRK-1", "assignee_id": lead}),
        )
        .await;
    assert_eq!(assigned["assignee"], "Claude", "{assigned}");
    let free = a
        .tool(
            "update_issue",
            json!({"issue": "TRK-1", "assignee_id": "none"}),
        )
        .await;
    assert!(free["assignee_id"].is_null(), "{free}");
}

/// TRK-202: an agent finds a person's id, and another agent's, in one call, and uses them.
#[sqlx::test(migrations = "../../migrations")]
async fn an_agent_finds_people_and_agents_by_name(pool: PgPool) {
    let a = agent(pool).await;
    let people = a.tool("list_members", json!({"kind": "people"})).await;
    let people = people["members"].as_array().unwrap().clone();
    assert_eq!(people.len(), 1, "{people:?}");
    assert_eq!(people[0]["email"], "owner@example.test");
    let agents = a
        .tool("list_members", json!({"kind": "agents", "name": "claude"}))
        .await;
    assert_eq!(agents["members"][0]["name"], "Claude", "{agents}");
    assert_eq!(agents["members"][0]["is_agent"], true);
    let nobody = a.tool("list_members", json!({"name": "nobody"})).await;
    assert_eq!(nobody["members"], json!([]));

    let made = a
        .tool(
            "create_issue",
            json!({"team": "TRK", "title": "For the owner",
                   "assignee_id": people[0]["id"],
                   "delegate_agent_id": agents["members"][0]["id"]}),
        )
        .await;
    assert_eq!(made["assignee_id"], people[0]["id"], "{made}");
    assert_eq!(
        made["delegate_agent_id"], agents["members"][0]["id"],
        "{made}"
    );
    let why = a.refused("list_members", json!({"kind": "bots"})).await;
    assert!(why.contains("\"people\" or \"agents\""), "{why}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn milestones_and_initiatives_are_kept_up_to_date(pool: PgPool) {
    let a = agent(pool).await;
    for name in ["Web app", "Desktop app"] {
        a.tool("create_project", json!({"name": name, "team": "TRK"}))
            .await;
    }
    a.tool(
        "create_milestone",
        json!({"project": "Web app", "name": "Beta", "target_date": "2030-03-01"}),
    )
    .await;
    a.tool(
        "create_issue",
        json!({"team": "TRK", "title": "One", "project": "Web app", "milestone": "Beta"}),
    )
    .await;
    let done = a
        .tool(
            "update_milestone",
            json!({"milestone": "Beta", "completed": true, "description": "First users"}),
        )
        .await;
    assert_eq!(
        (
            &done["completed"],
            &done["target_date"],
            &done["description"]
        ),
        (&json!(true), &json!("2030-03-01"), &json!("First users")),
        "{done}"
    );
    // Moving the issue to another project leaves the milestone behind.
    let moved = a
        .tool(
            "update_issue",
            json!({"issue": "TRK-1", "project": "Desktop app"}),
        )
        .await;
    assert!(moved["milestone"].is_null(), "{moved}");
    a.tool("delete_milestone", json!({"milestone": "Beta"}))
        .await;
    let projects = a.tool("list_projects", json!({})).await;
    assert!(
        projects["projects"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["milestones"] == json!([])),
        "{projects}"
    );

    a.tool(
        "create_initiative",
        json!({"name": "Parity", "projects": ["Web app", "Desktop app"]}),
    )
    .await;
    let changed = a
        .tool(
            "update_initiative",
            json!({"initiative": "Parity", "status": "active", "owner": "me",
                   "priority": "high", "target_date": "2030-06-30"}),
        )
        .await;
    assert_eq!(
        (
            &changed["status"],
            &changed["priority"],
            &changed["target_date"]
        ),
        (&json!("active"), &json!("high"), &json!("2030-06-30")),
        "{changed}"
    );
    // The plan row is there now: a second change updates it.
    let again = a
        .tool(
            "update_initiative",
            json!({"initiative": "Parity", "priority": "low"}),
        )
        .await;
    assert_eq!(again["priority"], "low");
    let smaller = a
        .tool(
            "remove_project_from_initiative",
            json!({"initiative": "Parity", "project": "Desktop app"}),
        )
        .await;
    assert_eq!(smaller["projects"].as_array().unwrap().len(), 1);
    a.tool(
        "post_initiative_update",
        json!({"initiative": "Parity", "health": "on_track", "body": "Web is close"}),
    )
    .await;
    let updates = a
        .tool("list_initiative_updates", json!({"initiative": "Parity"}))
        .await;
    assert_eq!(updates["updates"][0]["health"], "on_track", "{updates}");
}

/// The labels of TRK-1, as the tools answer them, in a stable order.
async fn labels_of(a: &Agent) -> Vec<String> {
    let issue = a.tool("get_issue", json!({"issue": "TRK-1"})).await;
    let mut names: Vec<String> = issue["labels"]
        .as_array()
        .unwrap_or_else(|| panic!("{issue}"))
        .iter()
        .map(|l| l.as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[sqlx::test(migrations = "../../migrations")]
async fn labels_are_added_and_removed_without_resending_the_list(pool: PgPool) {
    let a = agent(pool).await;
    for name in ["Bug", "Feature", "Triage"] {
        a.tool("create_label", json!({"name": name})).await;
    }
    a.tool(
        "create_issue",
        json!({"team": "TRK", "title": "Labelled", "labels": ["Bug", "Triage"]}),
    )
    .await;
    a.tool(
        "update_issue",
        json!({"issue": "TRK-1", "add_labels": ["feature", "Bug"], "remove_labels": ["Triage"]}),
    )
    .await;
    assert_eq!(labels_of(&a).await, ["Bug", "Feature"]);
    // Taking off a label the issue does not have changes nothing.
    a.tool(
        "update_issue",
        json!({"issue": "TRK-1", "remove_labels": ["Triage", "Bug"]}),
    )
    .await;
    assert_eq!(labels_of(&a).await, ["Feature"]);
    // `labels` still replaces them all, and the additions apply after it.
    a.tool(
        "update_issue",
        json!({"issue": "TRK-1", "labels": ["Triage"], "add_labels": ["Bug"]}),
    )
    .await;
    assert_eq!(labels_of(&a).await, ["Bug", "Triage"]);
    let both = a
        .refused(
            "update_issue",
            json!({"issue": "TRK-1", "add_labels": ["Bug"], "remove_labels": ["bug"]}),
        )
        .await;
    assert!(both.contains("both added and removed"), "{both}");
    let unknown = a
        .refused(
            "update_issue",
            json!({"issue": "TRK-1", "remove_labels": ["Nope"]}),
        )
        .await;
    assert!(unknown.contains("unknown label: Nope"), "{unknown}");
    assert_eq!(labels_of(&a).await, ["Bug", "Triage"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn two_writers_changing_labels_at_once_keep_both_changes(pool: PgPool) {
    let a = agent(pool).await;
    let names: Vec<String> = (0..8).map(|i| format!("L{i}")).collect();
    for name in &names {
        a.tool("create_label", json!({"name": name})).await;
    }
    a.tool(
        "create_issue",
        json!({"team": "TRK", "title": "Shared", "labels": ["L0", "L1", "L2", "L3"]}),
    )
    .await;
    // Two writers, each one label at a time: one adds L4..L7, the other takes off L0..L3.
    let adds = async {
        for name in &names[4..] {
            a.tool(
                "update_issue",
                json!({"issue": "TRK-1", "add_labels": [name]}),
            )
            .await;
        }
    };
    let removes = async {
        for name in &names[..4] {
            a.tool(
                "update_issue",
                json!({"issue": "TRK-1", "remove_labels": [name]}),
            )
            .await;
        }
    };
    tokio::join!(adds, removes);
    assert_eq!(labels_of(&a).await, names[4..]);
    // Many at once, each adding its own label back: none is lost.
    futures::future::join_all(names[..4].iter().map(|name| {
        a.tool(
            "update_issue",
            json!({"issue": "TRK-1", "add_labels": [name]}),
        )
    }))
    .await;
    assert_eq!(labels_of(&a).await, names);
}
