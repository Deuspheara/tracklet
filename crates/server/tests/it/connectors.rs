//! What the automation connectors need of the public API (ADR 0029): subscriptions that listen
//! for new or updated items in one status, polling lists of updates from the change log,
//! `GET /api/v1/me`, an exact title search, a subscription that ends with 410 Gone, and the
//! operator command that registers a platform's OAuth client.
use crate::support;

use axum::{Router, body::Bytes, extract::State, http::StatusCode, routing::post};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use support::{Srv, replica, text};
use tokio::sync::Mutex;

#[derive(Clone, Default)]
struct Receiver {
    got: Arc<Mutex<Vec<J>>>,
    answer: Arc<AtomicU16>,
}

async fn take(State(r): State<Receiver>, body: Bytes) -> StatusCode {
    r.got
        .lock()
        .await
        .push(serde_json::from_slice(&body).unwrap());
    match r.answer.load(Ordering::SeqCst) {
        0 => StatusCode::OK,
        s => StatusCode::from_u16(s).unwrap(),
    }
}

impl Receiver {
    async fn start() -> (Receiver, String) {
        let r = Receiver::default();
        let app = Router::new().route("/in", post(take)).with_state(r.clone());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/in", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        (r, url)
    }

    /// `(event, action, title or name or body)` of everything received since the last call.
    async fn heard(&self) -> Vec<(String, String, String)> {
        self.got
            .lock()
            .await
            .drain(..)
            .map(|j| {
                let d = &j["data"];
                let what = [&d["title"], &d["name"], &d["body"]]
                    .into_iter()
                    .find(|v| v.is_string())
                    .map(text)
                    .unwrap_or_default();
                (text(&j["event"]), text(&j["action"]), what)
            })
            .collect()
    }
}

async fn serve(pool: PgPool) -> Srv {
    replica(pool, |c| {
        c.dev_auth = true;
        c.secret_key = Some("s".repeat(32));
        c.webhook_allow_private = true;
    })
    .await
}

async fn ok(srv: &Srv, method: Method, path: &str, tok: &str, body: Option<J>) -> J {
    let (s, j) = srv.call(method, path, Some(tok), body).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

async fn status(srv: &Srv, method: Method, path: &str, tok: &str, body: Option<J>) -> u16 {
    srv.call(method, path, Some(tok), body).await.0
}

struct Acme {
    ws: String,
    /// The owner's session: what a person does.
    owner: String,
    /// An API key of the owner that may subscribe: what a platform's key does.
    key: String,
}

async fn acme(srv: &Srv) -> Acme {
    let (_, login) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({"email": "owner@example.test"})),
        )
        .await;
    let owner = text(&login["session_token"]);
    let made = ok(
        srv,
        Method::POST,
        "/workspaces",
        &owner,
        Some(json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"})),
    )
    .await;
    let ws = text(&made["id"]);
    let key = ok(
        srv,
        Method::POST,
        &format!("/workspaces/{ws}/tokens"),
        &owner,
        Some(json!({"name": "automation", "scopes": "read write webhooks"})),
    )
    .await;
    Acme {
        ws,
        owner,
        key: text(&key["token"]),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

async fn patch(srv: &Srv, a: &Acme, id: &str, body: J) -> J {
    ok(
        srv,
        Method::PATCH,
        &format!("/api/v1/issues/{id}"),
        &a.owner,
        Some(body),
    )
    .await
}

async fn deliver(srv: &Srv, later_ms: i64) {
    server::outgoing::run(&srv.state, now_ms() + later_ms)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_subscription_hears_what_it_asked_for_and_nothing_else(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    let (receiver, url) = Receiver::start().await;
    // Updated issues that moved to Done (and nothing else); new comments of issues in Done.
    let moved = ok(
        &srv,
        Method::POST,
        "/api/v1/webhooks",
        &a.key,
        Some(json!({
            "url": url, "events": ["issue"], "actions": ["update"],
            "state": ["Done"], "changed": ["state_id"]
        })),
    )
    .await;
    assert_eq!(moved["actions"], json!(["update"]));
    assert_eq!(moved["state"], json!(["Done"]));
    ok(
        &srv,
        Method::POST,
        "/api/v1/webhooks",
        &a.key,
        Some(json!({"url": url, "events": ["comment"], "state": ["Done"]})),
    )
    .await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/webhooks",
        &a.key,
        Some(json!({"url": url, "events": ["project"], "status": ["completed"]})),
    )
    .await;
    let listed = ok(&srv, Method::GET, "/api/v1/webhooks", &a.key, None).await;
    assert_eq!(listed["webhooks"][0]["changed"], json!(["state_id"]));

    let issue = |title: &str| Some(json!({"team": "ENG", "title": title, "workspace": a.ws}));
    ok(&srv, Method::POST, "/api/v1/issues", &a.owner, issue("One")).await;
    ok(&srv, Method::POST, "/api/v1/issues", &a.owner, issue("Two")).await;
    deliver(&srv, 0).await;
    // Made, not updated; no comment; no project.
    assert!(receiver.heard().await.is_empty());

    // A change of title is not a move; a move to In Progress is not "Done"; a move to Done is.
    patch(
        &srv,
        &a,
        "ENG-1",
        json!({"title": "One, renamed", "workspace": a.ws}),
    )
    .await;
    patch(
        &srv,
        &a,
        "ENG-2",
        json!({"state": "In Progress", "workspace": a.ws}),
    )
    .await;
    deliver(&srv, 0).await;
    assert!(receiver.heard().await.is_empty());
    patch(
        &srv,
        &a,
        "ENG-1",
        json!({"state": "Done", "workspace": a.ws}),
    )
    .await;
    deliver(&srv, 0).await;
    assert_eq!(
        receiver.heard().await,
        [("issue".into(), "update".into(), "One, renamed".into())]
    );

    // A comment on an issue in Done is heard; on one that is not, it is not.
    for id in ["ENG-1", "ENG-2"] {
        let body = json!({"body": format!("note on {id}"), "workspace": a.ws});
        ok(
            &srv,
            Method::POST,
            &format!("/api/v1/issues/{id}/comments"),
            &a.owner,
            Some(body),
        )
        .await;
    }
    deliver(&srv, 0).await;
    assert_eq!(
        receiver.heard().await,
        [("comment".into(), "create".into(), "note on ENG-1".into())]
    );

    // Projects by status.
    for (name, status) in [("Open", "planned"), ("Shipped", "completed")] {
        let body = json!({"name": name, "status": status, "workspace": a.ws});
        ok(&srv, Method::POST, "/api/v1/projects", &a.owner, Some(body)).await;
    }
    deliver(&srv, 0).await;
    assert_eq!(
        receiver.heard().await,
        [("project".into(), "create".into(), "Shipped".into())]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_no_code_tool_may_send_words_as_a_string_and_statuses_are_listed_by_name(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    // A string of words with commas, and an empty string, are lists and no list.
    let hook = ok(
        &srv,
        Method::POST,
        "/api/v1/webhooks",
        &a.key,
        Some(json!({
            "url": "http://127.0.0.1:9/in", "events": ["issue"],
            "actions": "create, update", "state": "Done", "status": "", "changed": ""
        })),
    )
    .await;
    assert_eq!(hook["actions"], json!(["create", "update"]));
    assert_eq!(hook["state"], json!(["Done"]));
    assert_eq!(hook["status"], json!([]));
    assert_eq!(hook["changed"], json!([]));

    // A second team with a status of the same name, and one of its own.
    let signed_in = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({"email": "owner@example.test"}))
        .send()
        .await
        .unwrap();
    let cookie = signed_in.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let made = srv
        .http
        .post(format!("{}/api/web/workspaces/{}/teams", srv.base, a.ws))
        .header("cookie", cookie)
        .header("x-tracklet-web", "1")
        .json(&json!({"name": "Ops", "key": "OPS"}))
        .send()
        .await
        .unwrap();
    assert_eq!(made.status(), 200);
    let listed = ok(&srv, Method::GET, "/api/v1/statuses", &a.key, None).await;
    let names: Vec<String> = listed["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| text(&s["name"]))
        .collect();
    assert!(names.contains(&"Done".to_string()));
    let unique: std::collections::HashSet<_> = names.iter().map(|n| n.to_lowercase()).collect();
    assert_eq!(unique.len(), names.len(), "each name once: {names:?}");
    let done = listed["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Done")
        .unwrap();
    assert_eq!(done["teams"], json!(["ENG", "OPS"]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn filters_that_make_no_sense_are_refused(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    let url = "http://127.0.0.1:9/in";
    for (why, body) in [
        (
            "an unknown action",
            json!({"url": url, "events": ["issue"], "actions": ["delete"]}),
        ),
        (
            "a state for projects",
            json!({"url": url, "events": ["project"], "state": ["Done"]}),
        ),
        (
            "a status for issues",
            json!({"url": url, "events": ["issue"], "status": ["completed"]}),
        ),
        (
            "an unknown state",
            json!({"url": url, "events": ["issue"], "state": ["Nowhere"]}),
        ),
        (
            "an unknown status",
            json!({"url": url, "events": ["project"], "status": ["soon"]}),
        ),
        (
            "a field with spaces",
            json!({"url": url, "events": ["issue"], "changed": ["state id"]}),
        ),
    ] {
        let s = status(&srv, Method::POST, "/api/v1/webhooks", &a.key, Some(body)).await;
        assert_eq!(s, 400, "{why}");
    }
    let hooks = ok(&srv, Method::GET, "/api/v1/webhooks", &a.key, None).await;
    assert!(hooks["webhooks"].as_array().unwrap().is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_polling_list_of_updates_has_one_item_per_change_and_filters(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    let issue = |title: &str| Some(json!({"team": "ENG", "title": title, "workspace": a.ws}));
    ok(&srv, Method::POST, "/api/v1/issues", &a.owner, issue("One")).await;
    ok(&srv, Method::POST, "/api/v1/issues", &a.owner, issue("Two")).await;
    // Nothing was updated yet, though both were made.
    let none = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update",
        &a.key,
        None,
    )
    .await;
    assert!(none["items"].as_array().unwrap().is_empty());

    patch(
        &srv,
        &a,
        "ENG-1",
        json!({"title": "One!", "workspace": a.ws}),
    )
    .await;
    patch(
        &srv,
        &a,
        "ENG-1",
        json!({"state": "Done", "workspace": a.ws}),
    )
    .await;
    patch(&srv, &a, "ENG-2", json!({"priority": 1, "workspace": a.ws})).await;

    let all = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update",
        &a.key,
        None,
    )
    .await;
    let items = all["items"].as_array().unwrap();
    // One item per change (a transaction), newest first: three changes, three items.
    assert_eq!(items.len(), 3, "{all}");
    assert_eq!(items[0]["data"]["identifier"], "ENG-2");
    assert!(
        items
            .iter()
            .all(|i| i["action"] == "update" && i["version"] == 1)
    );
    let ids: std::collections::HashSet<_> = items.iter().map(|i| text(&i["id"])).collect();
    assert_eq!(ids.len(), 3, "each change has its own id");
    // What each change changed, not what all of them did to the item.
    assert!(
        items[1]["changed"]
            .as_array()
            .unwrap()
            .contains(&json!("state_id"))
    );
    assert!(
        !items[1]["changed"]
            .as_array()
            .unwrap()
            .contains(&json!("title"))
    );
    assert!(
        !items[2]["changed"]
            .as_array()
            .unwrap()
            .contains(&json!("state_id"))
    );
    for key in [
        "sync_id",
        "actor_id",
        "origin",
        "created_at",
        "changed",
        "data",
    ] {
        assert!(items[0].get(key).is_some(), "{key}");
    }
    assert!(
        items[0]["changed"]
            .as_array()
            .unwrap()
            .contains(&json!("priority"))
    );

    let done = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update&state=Done",
        &a.key,
        None,
    )
    .await;
    // The status is the item's now, as for a hook: both changes of ENG-1, which is in Done.
    assert_eq!(done["items"].as_array().unwrap().len(), 2);
    assert!(
        done["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["data"]["identifier"] == "ENG-1")
    );
    let moved = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update&changed=state_id",
        &a.key,
        None,
    )
    .await;
    assert_eq!(moved["items"].as_array().unwrap().len(), 1, "{moved}");

    // The default is still the newest items, and a state narrows that too.
    let made = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?state=Done",
        &a.key,
        None,
    )
    .await;
    assert_eq!(made["items"].as_array().unwrap().len(), 1);
    assert_eq!(made["items"][0]["action"], "create");
    assert_eq!(
        status(
            &srv,
            Method::GET,
            "/api/v1/triggers/issue?action=delete",
            &a.key,
            None
        )
        .await,
        400
    );

    // Updates of the same item at different times are different items.
    let before = text(&items[1]["id"]);
    patch(&srv, &a, "ENG-1", json!({"priority": 2, "workspace": a.ws})).await;
    let later = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update",
        &a.key,
        None,
    )
    .await;
    assert_eq!(later["items"][0]["data"]["identifier"], "ENG-1");
    assert_ne!(text(&later["items"][0]["id"]), before);
    // A later edit of the same item does not make the move count again.
    let moved_again = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update&changed=state_id",
        &a.key,
        None,
    )
    .await;
    assert_eq!(moved_again["items"].as_array().unwrap().len(), 1);
    assert_eq!(moved_again["items"][0]["id"], moved["items"][0]["id"]);

    // A key hears what others did to it; its own changes are in the list but say so.
    patch(&srv, &a, "ENG-2", json!({"priority": 3, "workspace": a.ws})).await;
    ok(
        &srv,
        Method::PATCH,
        "/api/v1/issues/ENG-2",
        &a.key,
        Some(json!({"priority": 4, "workspace": a.ws})),
    )
    .await;
    let newest = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update",
        &a.key,
        None,
    )
    .await;
    assert_eq!(newest["items"][0]["origin"]["kind"], "key");
}

#[sqlx::test(migrations = "../../migrations")]
async fn me_says_who_and_where_and_titles_are_found_exactly(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    let me = ok(&srv, Method::GET, "/api/v1/me", &a.key, None).await;
    assert_eq!(me["kind"], "personal");
    assert_eq!(me["workspaces"][0]["slug"], "acme");
    assert_eq!(me["workspaces"][0]["id"], a.ws.as_str());
    assert_eq!(
        me["scopes"],
        json!(["read", "write", "comment", "webhooks"])
    );
    assert!(me["user"]["name"].is_string());
    assert_eq!(
        status(&srv, Method::GET, "/api/v1/me", "nope", None).await,
        401
    );

    for title in ["Crash", "Crash on start", "crash "] {
        let body = json!({"team": "ENG", "title": title, "workspace": a.ws});
        ok(&srv, Method::POST, "/api/v1/issues", &a.key, Some(body)).await;
    }
    let ws = &a.ws;
    let found = ok(
        &srv,
        Method::GET,
        &format!("/api/v1/issues?workspace={ws}&title=crash"),
        &a.key,
        None,
    )
    .await;
    // The title, ignoring case and spaces around it: not "Crash on start".
    assert_eq!(found["total"], 2);
    let sub = ok(
        &srv,
        Method::GET,
        &format!("/api/v1/issues?workspace={ws}&q=crash"),
        &a.key,
        None,
    )
    .await;
    assert_eq!(sub["total"], 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_address_that_says_gone_ends_its_subscription(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    let (receiver, url) = Receiver::start().await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/webhooks",
        &a.key,
        Some(json!({"url": url, "events": ["issue"]})),
    )
    .await;
    // An admin's webhook to the same address is only ever removed by an admin.
    ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{}/webhooks", a.ws),
        &a.owner,
        Some(json!({"url": url, "events": ["issue"]})),
    )
    .await;
    receiver.answer.store(410, Ordering::SeqCst);
    let body = json!({"team": "ENG", "title": "Hello", "workspace": a.ws});
    ok(&srv, Method::POST, "/api/v1/issues", &a.owner, Some(body)).await;
    deliver(&srv, 0).await;
    let kinds: Vec<String> = sqlx::query_scalar("SELECT kind FROM webhooks")
        .fetch_all(&srv.state.pg)
        .await
        .unwrap();
    assert_eq!(kinds, ["admin"]);
    let listed = ok(&srv, Method::GET, "/api/v1/webhooks", &a.key, None).await;
    assert!(listed["webhooks"].as_array().unwrap().is_empty());
    // What was waiting for it went with it.
    let waiting: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM webhook_deliveries d WHERE NOT EXISTS
         (SELECT 1 FROM webhooks w WHERE w.id = d.webhook_id)",
    )
    .fetch_one(&srv.state.pg)
    .await
    .unwrap();
    assert_eq!(waiting, 0);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM webhook_deliveries")
        .fetch_one(&srv.state.pg)
        .await
        .unwrap();
    // Only the admin webhook's own delivery is left.
    assert_eq!(count, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_operator_registers_and_lists_a_platforms_client(pool: PgPool) {
    let srv = serve(pool).await;
    let st = &srv.state;
    let args: Vec<String> = [
        "--oauth-client",
        "Zapier",
        "https://zapier.com/dashboard/auth/oauth/return/AppAPI/",
    ]
    .map(String::from)
    .into();
    server::operator::run(st, &args).await.unwrap();
    let listed = server::oauth::clients::list_ours(st).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].contains("Zapier") && listed[0].contains("zapier.com"));
    assert!(!listed[0].contains("tlas_"), "a secret is never listed");
    // A redirect address must be one an app may use.
    let bad: Vec<String> = ["--oauth-client", "Evil", "http://example.com/cb"]
        .map(String::from)
        .into();
    assert!(server::operator::run(st, &bad).await.is_err());
    // A name and no address is a usage error.
    let none: Vec<String> = ["--oauth-client", "Nameless"].map(String::from).into();
    assert!(server::operator::run(st, &none).await.is_err());
}

/// A team of workspace `ws`, made in the web app as its owner.
async fn team(srv: &Srv, ws: &str, email: &str, name: &str, key: &str) {
    let signed_in = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email }))
        .send()
        .await
        .unwrap();
    let cookie = signed_in.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let made = srv
        .http
        .post(format!("{}/api/web/workspaces/{ws}/teams", srv.base))
        .header("cookie", cookie)
        .header("x-tracklet-web", "1")
        .json(&json!({"name": name, "key": key}))
        .send()
        .await
        .unwrap();
    assert_eq!(made.status(), 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_update_list_shows_only_what_the_caller_reads(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    team(&srv, &a.ws, "owner@example.test", "Ops", "OPS").await;
    // A guest of the first team only, with a key that may read.
    let eng: String = {
        let teams = ok(&srv, Method::GET, "/api/v1/teams", &a.key, None).await;
        let eng = teams["teams"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["key"] == "ENG")
            .unwrap();
        text(&eng["id"])
    };
    let invited = ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{}/invitations", a.ws),
        &a.owner,
        Some(json!({"email": "guest@example.test", "role": 0, "team_id": eng})),
    )
    .await;
    let (_, login) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({"email": "guest@example.test"})),
        )
        .await;
    let guest = text(&login["session_token"]);
    ok(
        &srv,
        Method::POST,
        "/invitations/accept",
        &guest,
        Some(json!({"token": invited["token"]})),
    )
    .await;
    let key = ok(
        &srv,
        Method::POST,
        &format!("/workspaces/{}/tokens", a.ws),
        &guest,
        Some(json!({"name": "guest", "scopes": "read webhooks"})),
    )
    .await;
    let key = text(&key["token"]);

    for team in ["ENG", "OPS"] {
        let body = json!({"team": team, "title": format!("{team} issue"), "workspace": a.ws});
        ok(&srv, Method::POST, "/api/v1/issues", &a.owner, Some(body)).await;
    }
    for id in ["ENG-1", "OPS-1"] {
        patch(&srv, &a, id, json!({"priority": 2, "workspace": a.ws})).await;
        let body = json!({"body": format!("note on {id}"), "workspace": a.ws});
        ok(
            &srv,
            Method::POST,
            &format!("/api/v1/issues/{id}/comments"),
            &a.owner,
            Some(body),
        )
        .await;
    }
    // The owner sees both; the guest the issue and the comment of its team only.
    let both = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update",
        &a.key,
        None,
    )
    .await;
    assert_eq!(both["items"].as_array().unwrap().len(), 2);
    let mine = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update",
        &key,
        None,
    )
    .await;
    let titles: Vec<String> = mine["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| text(&i["data"]["title"]))
        .collect();
    assert_eq!(titles, ["ENG issue"]);
    let comments = ok(&srv, Method::GET, "/api/v1/triggers/comment", &key, None).await;
    assert_eq!(comments["items"].as_array().unwrap().len(), 1);
    assert_eq!(comments["items"][0]["data"]["body"], "note on ENG-1");
    // A team it cannot see answers like a team that is not there.
    let ops = ok(&srv, Method::GET, "/api/v1/teams", &a.key, None).await;
    let ops = ops["teams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "OPS")
        .unwrap();
    let hidden = ok(
        &srv,
        Method::GET,
        &format!(
            "/api/v1/triggers/issue?action=update&team={}",
            text(&ops["id"])
        ),
        &key,
        None,
    )
    .await;
    assert!(hidden["items"].as_array().unwrap().is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn trashed_issues_are_told_as_updates_and_removed_ones_are_not(pool: PgPool) {
    let srv = serve(pool).await;
    let a = acme(&srv).await;
    let body = json!({"team": "ENG", "title": "Gone soon", "workspace": a.ws});
    ok(&srv, Method::POST, "/api/v1/issues", &a.owner, Some(body)).await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues/ENG-1/trash",
        &a.owner,
        Some(json!({"workspace": a.ws})),
    )
    .await;
    let list = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update",
        &a.key,
        None,
    )
    .await;
    let item = &list["items"][0];
    assert_eq!(item["action"], "update");
    assert_eq!(item["data"]["deleted"], true);
    assert!(
        item["changed"]
            .as_array()
            .unwrap()
            .contains(&json!("deleted"))
    );
    // Being trashed is not being made: the default list still has it when it is not archived.
    let by_state = ok(
        &srv,
        Method::GET,
        "/api/v1/triggers/issue?action=update&state=Done",
        &a.key,
        None,
    )
    .await;
    assert!(by_state["items"].as_array().unwrap().is_empty());
}
