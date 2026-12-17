//! Tool handlers against a mock Tracklet HTTP API (records every request, replays canned JSON), plus
//! one end-to-end MCP session over an in-memory duplex pipe.
use super::*;
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
};
use rmcp::ServiceExt;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
struct Req {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    auth: String,
    body: Value,
}

type Log = Arc<Mutex<Vec<Req>>>;

async fn handle(
    State(log): State<Log>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let query = uri
        .query()
        .map(|q| {
            q.split('&')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.to_string(), v.replace("%20", " ").replace('+', " ")))
                .collect()
        })
        .unwrap_or_default();
    log.lock().unwrap().push(Req {
        method: method.to_string(),
        path: uri.path().to_string(),
        query,
        auth: headers
            .get("authorization")
            .and_then(|h| h.to_str().ok())
            .unwrap_or("")
            .to_string(),
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    });
    let path = uri.path();
    if path.contains("NOPE-1") {
        return (
            StatusCode::NOT_FOUND,
            r#"{"error":"issue not found"}"#.to_string(),
        );
    }
    if path.contains("FORBIDDEN") {
        return (StatusCode::FORBIDDEN, "plain text refusal".to_string());
    }
    let ok = match (method.as_str(), path) {
        ("GET", "/api/v1/teams") => json!({"teams":[{"key":"ENG","states":[{"name":"Todo"}]}]}),
        ("GET", "/api/v1/labels") => json!({"labels":[{"id":"l1","name":"bug"}]}),
        ("GET", "/api/v1/members") => json!({"members":[
            {"id":"u1","name":"Ada Lovelace","email":"ada@example.com","is_agent":false},
            {"id":"u2","name":"Coding agent","email":"bot@agents.local","is_agent":true},
            {"id":"u3","name":"Grace Hopper","email":"grace@example.com","is_agent":false},
        ]}),
        ("GET", "/api/v1/issues") => json!({"issues":[{"identifier":"ENG-1","title":"Crash"}]}),
        ("GET", "/api/v1/me") => json!({"user":{"id":"agent-me","name":"AwMesh"},"kind":"agent"}),
        ("GET", "/api/v1/me/delegated") => json!({"issues":[{"identifier":"ENG-2"}]}),
        ("POST", "/api/v1/issues") => json!({"identifier":"ENG-3"}),
        ("POST", "/api/v1/issues/bulk") => {
            json!({"dry_run": true, "matched": 19, "updated": [], "unchanged": [], "failed": []})
        }
        _ => json!({"ok": true, "path": path}),
    };
    (StatusCode::OK, ok.to_string())
}

async fn mock(workspace: Option<&str>) -> (Tracklet, Log) {
    let log: Log = Arc::default();
    let app = Router::new().fallback(handle).with_state(log.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (over_http(&format!("http://{addr}"), workspace), log)
}

fn over_http(base: &str, workspace: Option<&str>) -> Tracklet {
    let api = HttpApi {
        http: reqwest::Client::new(),
        base: base.to_string(),
        token: "tok-123".into(),
    };
    Tracklet::new(Arc::new(api), workspace.map(str::to_string))
}

fn last(log: &Log) -> Req {
    log.lock().unwrap().last().cloned().expect("a request")
}
fn q<'a>(r: &'a Req, k: &str) -> Option<&'a str> {
    r.query
        .iter()
        .find(|(a, _)| a == k)
        .map(|(_, v)| v.as_str())
}
fn json_of(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

#[tokio::test]
async fn list_teams_and_labels_are_authenticated_gets() {
    let (t, log) = mock(None).await;
    let teams = json_of(&t.list_teams().await.unwrap());
    assert_eq!(teams["teams"][0]["key"], "ENG");
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("GET", "/api/v1/teams")
    );
    assert_eq!(r.auth, "Bearer tok-123");
    assert!(
        q(&r, "workspace").is_none(),
        "no workspace unless configured"
    );

    let labels = json_of(&t.list_labels().await.unwrap());
    assert_eq!(labels["labels"][0]["name"], "bug");
    assert_eq!(last(&log).path, "/api/v1/labels");
}

#[tokio::test]
async fn list_members_finds_people_and_agents_in_one_call() {
    let (t, log) = mock(Some("ws-1")).await;
    let ids = |text: String| -> Vec<String> {
        json_of(&text)["members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap().to_string())
            .collect()
    };
    let members = |kind: Option<&str>, name: Option<&str>| MembersParams {
        kind: kind.map(str::to_string),
        name: name.map(str::to_string),
    };
    let all = t
        .list_members(Parameters(members(None, None)))
        .await
        .unwrap();
    assert_eq!(ids(all), ["u1", "u2", "u3"]);
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("GET", "/api/v1/members")
    );
    assert_eq!(q(&r, "workspace"), Some("ws-1"));

    let agents = t.list_members(Parameters(members(Some("agents"), None)));
    assert_eq!(ids(agents.await.unwrap()), ["u2"]);
    let people = t.list_members(Parameters(members(Some("people"), None)));
    assert_eq!(ids(people.await.unwrap()), ["u1", "u3"]);
    // By part of a name or an email, ignoring case, and with the kind.
    let grace = t.list_members(Parameters(members(None, Some(" HOPPER "))));
    assert_eq!(ids(grace.await.unwrap()), ["u3"]);
    let ada = t.list_members(Parameters(members(Some("people"), Some("ada@"))));
    assert_eq!(ids(ada.await.unwrap()), ["u1"]);
    let none = t.list_members(Parameters(members(Some("agents"), Some("ada"))));
    assert!(ids(none.await.unwrap()).is_empty());

    let sent = log.lock().unwrap().len();
    let e = t
        .list_members(Parameters(members(Some("robots"), None)))
        .await
        .unwrap_err();
    assert!(e.message.contains("\"people\" or \"agents\""), "{e:?}");
    assert_eq!(log.lock().unwrap().len(), sent, "nothing asked");
}

#[test]
fn an_answer_of_another_shape_is_passed_on() {
    assert_eq!(members_matching("not json", Some(true), None), "not json");
    assert_eq!(
        members_matching(r#"{"x":1}"#, None, Some("a")),
        r#"{"x":1}"#
    );
}

#[tokio::test]
async fn workspace_is_sent_as_query_and_in_bodies() {
    let (t, log) = mock(Some("ws-1")).await;
    t.list_labels().await.unwrap();
    assert_eq!(q(&last(&log), "workspace"), Some("ws-1"));
    t.comment(Parameters(CommentParams {
        issue: "ENG-1".into(),
        body: "hi".into(),
    }))
    .await
    .unwrap();
    assert_eq!(last(&log).body["workspace"], "ws-1");
}

#[tokio::test]
async fn search_maps_params_to_query_string() {
    let (t, log) = mock(None).await;
    let out = t
        .search_issues(Parameters(SearchParams {
            query: Some("crash".into()),
            state: Some("In Progress".into()),
            team: Some("ENG".into()),
            assignee_id: Some("u-9".into()),
            delegate: Some("me".into()),
            limit: Some(5),
            project: Some("Web v2".into()),
            open: Some(true),
            ..Default::default()
        }))
        .await
        .unwrap();
    assert_eq!(json_of(&out)["issues"][0]["identifier"], "ENG-1");
    let r = last(&log);
    assert_eq!(r.path, "/api/v1/issues");
    assert_eq!(q(&r, "q"), Some("crash"));
    assert_eq!(q(&r, "state"), Some("In Progress"));
    assert_eq!(q(&r, "team"), Some("ENG"));
    assert_eq!(q(&r, "assignee"), Some("u-9"));
    assert_eq!(q(&r, "delegate"), Some("me"));
    assert_eq!(q(&r, "limit"), Some("5"));
    assert_eq!(q(&r, "project"), Some("Web v2"));
    assert_eq!(q(&r, "open"), Some("true"));
    assert_eq!(q(&r, "brief"), Some("true"));

    t.search_issues(Parameters(SearchParams::default()))
        .await
        .unwrap();
    assert_eq!(
        last(&log).query,
        [("brief".to_string(), "true".to_string())],
        "no filters, only the short form"
    );
}

#[tokio::test]
async fn get_issue_hits_the_identifier_path() {
    let (t, log) = mock(None).await;
    t.get_issue(Parameters(IssueRef {
        issue: "ENG-42".into(),
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("GET", "/api/v1/issues/ENG-42")
    );
}

#[tokio::test]
async fn create_issue_sends_only_the_given_fields() {
    let (t, log) = mock(None).await;
    let out = t
        .create_issue(Parameters(CreateParams {
            team: "ENG".into(),
            title: "Ship it".into(),
            priority: Some(2),
            delegate_agent_id: Some("agent-1".into()),
            ..Default::default()
        }))
        .await
        .unwrap();
    assert_eq!(json_of(&out)["identifier"], "ENG-3");
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("POST", "/api/v1/issues")
    );
    assert_eq!(
        r.body,
        json!({"team":"ENG","title":"Ship it","priority":2,"delegate_agent_id":"agent-1"})
    );
}

#[tokio::test]
async fn update_issue_patches_and_none_clears() {
    let (t, log) = mock(None).await;
    t.update_issue(Parameters(UpdateParams {
        issue: "ENG-7".into(),
        title: Some("New".into()),
        assignee_id: Some("none".into()),
        delegate_agent_id: Some("NONE".into()),
        label_ids: Some(vec!["l1".into(), "l2".into()]),
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("PATCH", "/api/v1/issues/ENG-7")
    );
    assert_eq!(
        r.body,
        json!({"title":"New","assignee_id":null,"delegate_agent_id":null,"label_ids":["l1","l2"]})
    );
}

#[tokio::test]
async fn me_as_delegate_is_the_token_own_user() {
    let (t, log) = mock(None).await;
    t.update_issue(Parameters(UpdateParams {
        issue: "ENG-7".into(),
        delegate_agent_id: Some(" Me ".into()),
        ..Default::default()
    }))
    .await
    .unwrap();
    let sent: Vec<(String, String)> = log
        .lock()
        .unwrap()
        .iter()
        .map(|r| (r.method.clone(), r.path.clone()))
        .collect();
    assert_eq!(
        sent,
        [
            ("GET".to_string(), "/api/v1/me".to_string()),
            ("PATCH".to_string(), "/api/v1/issues/ENG-7".to_string())
        ]
    );
    assert_eq!(last(&log).body, json!({"delegate_agent_id":"agent-me"}));
    t.create_issue(Parameters(CreateParams {
        team: "ENG".into(),
        title: "Mine".into(),
        delegate_agent_id: Some("me".into()),
        ..Default::default()
    }))
    .await
    .unwrap();
    assert_eq!(last(&log).body["delegate_agent_id"], "agent-me");
}

#[tokio::test]
async fn update_issue_sends_labels_to_add_and_remove() {
    let (t, log) = mock(None).await;
    t.update_issue(Parameters(UpdateParams {
        issue: "ENG-7".into(),
        add_labels: Some(vec!["Bug".into()]),
        remove_labels: Some(vec!["Triage".into()]),
        ..Default::default()
    }))
    .await
    .unwrap();
    assert_eq!(
        last(&log).body,
        json!({"add_labels":["Bug"],"remove_labels":["Triage"]})
    );
}

#[tokio::test]
async fn a_bulk_update_is_a_dry_run_until_confirmed_with_the_count() {
    let (t, log) = mock(Some("ws-1")).await;
    let params = || BulkParams {
        filter: Some(BulkFilter {
            query: Some("login".into()),
            team: Some("ENG".into()),
            assignee_id: Some("u1".into()),
            ..Default::default()
        }),
        patch: BulkPatch {
            assignee_id: Some("u3".into()),
            add_labels: Some(vec!["Bug".into()]),
            ..Default::default()
        },
        ..Default::default()
    };
    let answer = t.bulk_update_issues(Parameters(params())).await.unwrap();
    assert!(answer.contains("Nothing was changed"), "{answer}");
    assert!(answer.contains("expect: 19"), "{answer}");
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("POST", "/api/v1/issues/bulk")
    );
    assert_eq!(
        r.body,
        json!({
            "workspace": "ws-1",
            "dry_run": true,
            "filter": {"q": "login", "team": "ENG", "assignee": "u1"},
            "patch": {"assignee_id": "u3", "add_labels": ["Bug"]},
        })
    );

    // Applying needs the count the dry run saw.
    let sent = log.lock().unwrap().len();
    let refused = t
        .bulk_update_issues(Parameters(BulkParams {
            confirm: true,
            ..params()
        }))
        .await
        .unwrap_err();
    assert!(refused.message.contains("expect"), "{refused:?}");
    assert_eq!(log.lock().unwrap().len(), sent, "nothing was sent");

    t.bulk_update_issues(Parameters(BulkParams {
        confirm: true,
        expect: Some(19),
        ..params()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(r.body["dry_run"], json!(false));
    assert_eq!(r.body["expect"], json!(19));
}

#[tokio::test]
async fn a_bulk_update_takes_no_title_or_description() {
    let title: Result<BulkParams, _> = serde_json::from_value(json!({
        "issues": ["ENG-1"], "patch": {"title": "Same for all"}
    }));
    assert!(title.is_err());
    let description: Result<BulkParams, _> = serde_json::from_value(json!({
        "view": "Mine", "patch": {"description": "x"}
    }));
    assert!(description.is_err());
}

#[tokio::test]
async fn the_description_history_is_listed_or_read_by_version() {
    let (t, log) = mock(Some("ws-1")).await;
    t.get_description_history(Parameters(HistoryParams {
        issue: "ENG-1".into(),
        version: None,
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("GET", "/api/v1/issues/ENG-1/description-versions")
    );
    assert_eq!(q(&r, "workspace"), Some("ws-1"));
    t.get_description_history(Parameters(HistoryParams {
        issue: "ENG-1".into(),
        version: Some("latest".into()),
    }))
    .await
    .unwrap();
    assert_eq!(
        last(&log).path,
        "/api/v1/issues/ENG-1/description-versions/latest"
    );
}

#[test]
fn agents_are_told_to_keep_the_description_as_the_spec() {
    let tools = Tracklet::all_tools().list_all();
    let about = |name: &str| {
        tools
            .iter()
            .find(|t| t.name == name)
            .and_then(|t| t.description.clone())
            .unwrap_or_default()
            .to_string()
    };
    assert!(about("update_issue").contains("put progress, findings and status in comments"));
    assert!(about("create_issue").contains("is the spec"));
}

#[tokio::test]
async fn project_changes_reads_a_window_of_a_project() {
    let (t, log) = mock(Some("ws-1")).await;
    t.project_changes(Parameters(ChangesParams {
        project: "Sync and server".into(),
        since: Some("7d".into()),
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("GET", "/api/v1/projects/Sync%20and%20server/changes")
    );
    assert_eq!(q(&r, "since"), Some("7d"));
    assert_eq!(q(&r, "workspace"), Some("ws-1"));
    t.project_changes(Parameters(ChangesParams {
        project: "Web".into(),
        since: None,
    }))
    .await
    .unwrap();
    assert_eq!(q(&last(&log), "since"), None);
}

#[tokio::test]
async fn comment_posts_the_body() {
    let (t, log) = mock(None).await;
    t.comment(Parameters(CommentParams {
        issue: "ENG-1".into(),
        body: "Looks good".into(),
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(r.path, "/api/v1/issues/ENG-1/comments");
    assert_eq!(r.body, json!({"body":"Looks good"}));
}

#[tokio::test]
async fn a_branch_is_set_and_cleared_and_never_carries_a_path() {
    let (t, log) = mock(None).await;
    t.set_issue_branch(Parameters(BranchParams {
        issue: "ENG-1".into(),
        branch: "fix/login".into(),
        status: Some("pushed".into()),
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("PUT", "/api/v1/issues/ENG-1/branch")
    );
    assert_eq!(r.body, json!({"branch": "fix/login", "status": "pushed"}));
    t.set_issue_branch(Parameters(BranchParams {
        issue: "ENG-1".into(),
        clear: true,
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("DELETE", "/api/v1/issues/ENG-1/branch")
    );
    // A local path is not a parameter: the call is refused before anything is sent.
    let with_path: Result<BranchParams, _> =
        serde_json::from_value(json!({"issue": "ENG-1", "branch": "b", "path": "/Users/x/w"}));
    assert!(with_path.is_err());
}

#[tokio::test]
async fn a_subscription_is_set_muted_and_cleared() {
    let (t, log) = mock(None).await;
    for on in [true, false] {
        t.set_issue_subscription(Parameters(SubscriptionParams {
            issue: "ENG-1".into(),
            subscribed: Some(on),
            ..Default::default()
        }))
        .await
        .unwrap();
        let r = last(&log);
        assert_eq!(
            (r.method.as_str(), r.path.as_str()),
            ("PUT", "/api/v1/issues/ENG-1/subscription")
        );
        assert_eq!(r.body, json!({"subscribed": on}));
    }
    t.set_issue_subscription(Parameters(SubscriptionParams {
        issue: "ENG-1".into(),
        clear: true,
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("DELETE", "/api/v1/issues/ENG-1/subscription")
    );
    // Saying nothing mutes nothing: the call is refused before anything is sent.
    let before = log.lock().unwrap().len();
    let silent = t
        .set_issue_subscription(Parameters(SubscriptionParams {
            issue: "ENG-1".into(),
            ..Default::default()
        }))
        .await;
    assert!(silent.is_err());
    assert_eq!(log.lock().unwrap().len(), before);
}

#[tokio::test]
async fn delegated_and_move_state() {
    let (t, log) = mock(None).await;
    let d = json_of(&t.list_my_delegated_issues().await.unwrap());
    assert_eq!(d["issues"][0]["identifier"], "ENG-2");
    assert_eq!(last(&log).path, "/api/v1/me/delegated");

    t.move_state(Parameters(MoveParams {
        issue: "ENG-2".into(),
        state: "Done".into(),
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("POST", "/api/v1/issues/ENG-2/state")
    );
    assert_eq!(r.body, json!({"state":"Done"}));
}

#[tokio::test]
async fn server_errors_surface_their_message() {
    let (t, _) = mock(None).await;
    let e = t
        .get_issue(Parameters(IssueRef {
            issue: "NOPE-1".into(),
        }))
        .await
        .unwrap_err();
    assert!(
        e.message.contains("404") && e.message.contains("issue not found"),
        "{}",
        e.message
    );
    let e = t
        .get_issue(Parameters(IssueRef {
            issue: "FORBIDDEN".into(),
        }))
        .await
        .unwrap_err();
    assert!(e.message.contains("plain text refusal"));
}

#[tokio::test]
async fn unreachable_server_is_an_internal_error() {
    let t = over_http("http://127.0.0.1:1", None);
    let e = t.list_teams().await.unwrap_err();
    assert!(e.message.contains("cannot reach Tracklet"));
}

#[tokio::test]
async fn changes_name_their_row_in_the_path_and_send_only_what_was_given() {
    let (t, log) = mock(Some("ws-1")).await;
    t.update_dashboard(Parameters(planning::DashboardParams {
        dashboard: Some("Team health".into()),
        tiles: Some(vec![planning::Tile {
            slice: Some("priority".into()),
            ..Default::default()
        }]),
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("PATCH", "/api/v1/dashboards/Team%20health")
    );
    assert_eq!(
        r.body,
        json!({"tiles": [{"slice": "priority"}], "workspace": "ws-1"})
    );

    t.update_milestone(Parameters(upkeep::MilestoneChange {
        milestone: "Daily driver".into(),
        completed: Some(true),
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(r.path, "/api/v1/milestones/Daily%20driver");
    assert_eq!(r.body, json!({"completed": true, "workspace": "ws-1"}));

    t.update_issue(Parameters(UpdateParams {
        issue: "ENG-7".into(),
        estimate: Some(NumberOrNone::Number(3)),
        due_date: Some("none".into()),
        ..Default::default()
    }))
    .await
    .unwrap();
    assert_eq!(
        last(&log).body,
        json!({"estimate": 3, "due_date": "none", "workspace": "ws-1"})
    );

    let unnamed = t
        .update_view(Parameters(planning::ViewParams::default()))
        .await
        .unwrap_err();
    assert!(unnamed.message.contains("which view"));
}

#[test]
fn opt_id_semantics() {
    assert_eq!(opt_id(&None), None);
    assert_eq!(opt_id(&Some("None".into())), Some(Value::Null));
    assert_eq!(opt_id(&Some("u1".into())), Some(json!("u1")));
}

/// Full protocol: initialize, tools/list, tools/call over an in-memory pipe (same framing as stdio).
#[tokio::test]
async fn mcp_session_over_a_duplex_pipe() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let (t, log) = mock(None).await;
    let (client, server_side) = tokio::io::duplex(64 * 1024);
    let (sr, sw) = tokio::io::split(server_side);
    tokio::spawn(async move {
        let svc = t.serve((sr, sw)).await.unwrap();
        let _ = svc.waiting().await;
    });
    let (cr, mut cw) = tokio::io::split(client);
    let mut lines = BufReader::new(cr).lines();
    let mut send = async |v: Value| {
        cw.write_all(format!("{v}\n").as_bytes()).await.unwrap();
    };
    send(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
    )
    .await;
    let init = json_of(&lines.next_line().await.unwrap().unwrap());
    assert!(init["result"]["serverInfo"].is_object());
    send(json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}})).await;

    send(json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}})).await;
    let list = json_of(&lines.next_line().await.unwrap().unwrap());
    let mut names: Vec<String> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "add_project_to_initiative",
            "archive_document",
            "archive_issue",
            "bulk_update_issues",
            "comment",
            "create_cycle",
            "create_dashboard",
            "create_document",
            "create_initiative",
            "create_issue",
            "create_label",
            "create_milestone",
            "create_project",
            "create_view",
            "dashboard_options",
            "delete_cycle",
            "delete_dashboard",
            "delete_issue",
            "delete_milestone",
            "delete_view",
            "get_action",
            "get_description_history",
            "get_document",
            "get_issue",
            "link_pr_to_issue",
            "list_cycles",
            "list_dashboards",
            "list_documents",
            "list_initiative_updates",
            "list_initiatives",
            "list_labels",
            "list_members",
            "list_my_delegated_issues",
            "list_project_updates",
            "list_projects",
            "list_teams",
            "list_views",
            "move_state",
            "post_initiative_update",
            "post_project_update",
            "project_changes",
            "read_attachment",
            "relate_issues",
            "remove_project_from_initiative",
            "search_issues",
            "set_issue_branch",
            "set_issue_subscription",
            "unrelate_issues",
            "update_cycle",
            "update_dashboard",
            "update_document",
            "update_initiative",
            "update_issue",
            "update_milestone",
            "update_project",
            "update_view",
        ]
    );

    send(
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{
        "name":"move_state","arguments":{"issue":"ENG-9","state":"Done"}}}),
    )
    .await;
    let call = json_of(&lines.next_line().await.unwrap().unwrap());
    assert_ne!(call["result"]["isError"], json!(true));
    assert_eq!(last(&log).path, "/api/v1/issues/ENG-9/state");
    send(
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{
        "name":"get_issue","arguments":{"issue":"NOPE-1"}}}),
    )
    .await;
    let bad = json_of(&lines.next_line().await.unwrap().unwrap());
    assert!(
        bad.get("error").is_some() || bad["result"]["isError"] == json!(true),
        "{bad}"
    );
}

#[tokio::test]
async fn names_with_spaces_or_slashes_stay_one_path_segment() {
    let (t, log) = mock(None).await;
    t.list_project_updates(Parameters(tools::ProjectRef {
        project: "Web / app?".into(),
    }))
    .await
    .unwrap();
    assert_eq!(
        last(&log).path,
        "/api/v1/projects/Web%20%2F%20app%3F/updates"
    );
    t.unrelate_issues(Parameters(tools::UnrelateParams {
        issue: "ENG-1".into(),
        other: "ENG-2".into(),
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("DELETE", "/api/v1/issues/ENG-1/relations/ENG-2")
    );
}

#[test]
fn the_read_only_endpoint_offers_the_reading_tools_alone() {
    let open: Open = Arc::new(|_| Err(ErrorData::internal_error("unused", None)));
    let names = |read_only| {
        let mut names: Vec<String> = Remote::new(open.clone(), read_only)
            .tools()
            .iter()
            .map(|t| t.name.to_string())
            .collect();
        names.sort();
        names
    };
    let mut reading: Vec<&str> = READING.to_vec();
    reading.sort();
    assert_eq!(names(true), reading, "every reading tool exists");
    assert!(names(false).len() > reading.len());
}

#[tokio::test]
async fn gated_actions_go_through_the_gate_with_the_workspace() {
    let (t, log) = mock(Some("ws-1")).await;
    t.link_pr_to_issue(Parameters(crate::agent::LinkParams {
        issue: "ENG-1".into(),
        pull_request: "acme/app#1".into(),
        comment: None,
    }))
    .await
    .unwrap();
    let sent = last(&log);
    assert_eq!(
        (sent.method.as_str(), sent.path.as_str()),
        ("POST", "/api/v1/ai/tools/link_pr_to_issue")
    );
    assert_eq!(
        sent.body,
        json!({
            "input": {"issue": "ENG-1", "pull_request": "acme/app#1"},
            "workspace": "ws-1"
        })
    );
    // An id cannot walk out of its place in the address.
    t.get_action(Parameters(crate::agent::ActionRef {
        call: "c 1/..".into(),
    }))
    .await
    .unwrap();
    assert_eq!(last(&log).path, "/api/v1/ai/calls/c%201%2F..");
}
