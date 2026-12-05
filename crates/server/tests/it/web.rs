//! The browser app's API end to end (real axum + Postgres): cookie sign-in and its protections,
//! reading and paging, writing, description conflicts, the inbox and the live event stream.
use crate::support;

use reqwest::{Method, Response, StatusCode, header};
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use support::Srv;

/// A signed-in browser in one workspace.
struct Browser<'a> {
    srv: &'a Srv,
    cookie: String,
}

impl Browser<'_> {
    async fn request(&self, method: Method, path: &str, body: Option<J>) -> Response {
        let mut r = self
            .srv
            .http
            .request(method, format!("{}/api/web{path}", self.srv.base))
            .header(header::COOKIE, &self.cookie)
            .header("x-tracklet-web", "1");
        if let Some(b) = body {
            r = r.json(&b);
        }
        r.send().await.unwrap()
    }

    /// A request that may be sent again under the same `key`.
    async fn keyed(&self, method: Method, path: &str, key: &str, body: Option<J>) -> Response {
        let mut r = self
            .srv
            .http
            .request(method, format!("{}/api/web{path}", self.srv.base))
            .header(header::COOKIE, &self.cookie)
            .header("x-tracklet-web", "1")
            .header("idempotency-key", key);
        if let Some(b) = body {
            r = r.json(&b);
        }
        r.send().await.unwrap()
    }

    async fn call(&self, method: Method, path: &str, body: Option<J>) -> (StatusCode, J) {
        let r = self.request(method, path, body).await;
        (r.status(), r.json().await.unwrap_or(J::Null))
    }

    async fn get(&self, path: &str) -> J {
        let (status, body) = self.call(Method::GET, path, None).await;
        assert_eq!(status, 200, "GET {path}: {body}");
        body
    }

    async fn send(&self, method: Method, path: &str, body: J) -> J {
        let (status, answer) = self.call(method.clone(), path, Some(body)).await;
        assert_eq!(status, 200, "{method} {path}: {answer}");
        answer
    }

    /// The cookie's value is the session token, which the other APIs take as a bearer token.
    fn token(&self) -> &str {
        self.cookie.split_once('=').unwrap().1
    }
}

async fn serve(pool: PgPool) -> Srv {
    support::server(pool, |c| c.dev_auth = true).await.0
}

async fn sign_in<'a>(srv: &'a Srv, email: &str) -> Browser<'a> {
    let r = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let set = r.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .to_string();
    for flag in ["HttpOnly", "SameSite=Lax", "Path=/api/web"] {
        assert!(set.contains(flag), "{set}");
    }
    let cookie = set.split(';').next().unwrap().to_string();
    Browser { srv, cookie }
}

struct Seeded<'a> {
    ada: Browser<'a>,
    /// `/workspaces/{id}`.
    base: String,
    workspace: String,
    team: String,
}

async fn seeded(srv: &Srv) -> Seeded<'_> {
    let ada = sign_in(srv, "ada@web.test").await;
    let (status, made) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(ada.token()),
            Some(json!({ "name": "Web", "slug": "web", "team_name": "Engineering", "team_key": "ENG" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    let workspace = text(&made["id"]);
    Seeded {
        base: format!("/workspaces/{workspace}"),
        team: text(&made["team_id"]),
        workspace,
        ada,
    }
}

fn text(v: &J) -> String {
    v.as_str()
        .unwrap_or_else(|| panic!("not a string: {v}"))
        .to_string()
}

impl Seeded<'_> {
    async fn issue(&self, title: &str, priority: i64) -> J {
        self.ada
            .send(
                Method::POST,
                &format!("{}/issues", self.base),
                json!({ "team_id": self.team, "title": title, "priority": priority }),
            )
            .await
    }

    /// The id of the team's status called `name`.
    async fn state(&self, name: &str) -> String {
        let directory = self.ada.get(&format!("{}/directory", self.base)).await;
        let states = directory["teams"][0]["states"].as_array().unwrap().clone();
        let found = states.iter().find(|s| s["name"] == name);
        text(&found.unwrap_or_else(|| panic!("no state {name}: {states:?}"))["id"])
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_cookie_signs_in_and_writes_need_proof_of_origin(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let session = s.ada.get("/session").await;
    assert_eq!(session["account"]["email"], "ada@web.test");
    assert_eq!(session["workspaces"][0]["slug"], "web");

    let url = |path: &str| format!("{}/api/web{path}", srv.base);
    // No cookie, or the browser's session sent as a bearer token: not signed in.
    let anonymous = srv.http.get(url("/session")).send().await.unwrap();
    assert_eq!(anonymous.status(), 401);
    let bearer = srv.http.get(url("/session")).bearer_auth(s.ada.token());
    assert_eq!(bearer.send().await.unwrap().status(), 401);

    // A write with the cookie alone, or from another site, is refused.
    let write = || {
        srv.http
            .post(url(&format!("{}/issues", s.base)))
            .header(header::COOKIE, &s.ada.cookie)
            .json(&json!({ "team_id": s.team, "title": "forged" }))
    };
    assert_eq!(write().send().await.unwrap().status(), 403);
    let foreign = write()
        .header("x-tracklet-web", "1")
        .header(header::ORIGIN, "https://evil.example");
    assert_eq!(foreign.send().await.unwrap().status(), 403);
    let own = write()
        .header("x-tracklet-web", "1")
        .header(header::ORIGIN, &srv.base);
    assert_eq!(own.send().await.unwrap().status(), 200);

    // No cross-origin permission on the web API; the public API keeps its own.
    let preflight = |path: &str| {
        srv.http
            .request(Method::OPTIONS, format!("{}{path}", srv.base))
            .header(header::ORIGIN, "https://evil.example")
            .header("access-control-request-method", "GET")
            .send()
    };
    let web = preflight("/api/web/session").await.unwrap();
    assert!(
        !web.headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
    let public = preflight("/api/v1/teams").await.unwrap();
    assert!(
        public
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );

    // Signing out ends the session.
    let (status, _) = s.ada.call(Method::POST, "/auth/sign-out", None).await;
    assert_eq!(status, 200);
    assert_eq!(s.ada.call(Method::GET, "/session", None).await.0, 401);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_mailed_link_signs_the_browser_in_once(pool: PgPool) {
    let (srv, mail) = support::server(pool, |_| {}).await;
    let post = |path: &str, body: J| {
        srv.http
            .post(format!("{}/api/web{path}", srv.base))
            .header("x-tracklet-web", "1")
            .json(&body)
            .send()
    };
    let asked = post("/auth/email", json!({ "email": "ada@web.test" }))
        .await
        .unwrap();
    assert_eq!(asked.status(), 200);
    let sent = mail.next().await;
    // The mail offers the browser app first.
    assert!(
        sent.body.contains("/auth/open?from=web#ml_"),
        "{}",
        sent.body
    );
    let token = sent.token("ml_");
    let peeked = post("/auth/peek", json!({ "token": token })).await.unwrap();
    assert_eq!(peeked.json::<J>().await.unwrap()["email"], "ada@web.test");
    let followed = post("/auth/link", json!({ "token": token })).await.unwrap();
    assert_eq!(followed.status(), 200);
    assert!(followed.headers().contains_key(header::SET_COOKIE));
    let again = post("/auth/link", json!({ "token": token })).await.unwrap();
    assert_eq!(again.status(), 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_stranger_reads_nothing(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    s.issue("Private", 0).await;
    let eve = sign_in(&srv, "eve@else.test").await;
    for path in ["directory", "issues", "inbox", "projects", "events"] {
        let (status, body) = eve
            .call(Method::GET, &format!("{}/{path}", s.base), None)
            .await;
        assert_eq!(status, 403, "{path}: {body}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn lists_group_filter_and_page(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let progress = s.state("In Progress").await;
    let backlog = s.state("Backlog").await;
    let low = s.issue("Low one", 4).await;
    s.issue("Urgent one", 1).await;
    let moved = s.issue("Moved one", 0).await;
    let later = s.issue("Later one", 2).await;
    for (issue, state) in [(&moved, &progress), (&later, &backlog)] {
        s.ada
            .send(
                Method::PATCH,
                &format!("{}/issues/{}", s.base, text(&issue["id"])),
                json!({ "state_id": state }),
            )
            .await;
    }

    let titles = |page: &J| -> Vec<String> {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| text(&i["title"]))
            .collect()
    };
    let all = s.ada.get(&format!("{}/issues", s.base)).await;
    // Started, then todo by priority, then backlog.
    assert_eq!(
        titles(&all),
        ["Moved one", "Urgent one", "Low one", "Later one"]
    );
    assert_eq!(all["total"], 4);
    let groups: Vec<(String, i64)> = all["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (text(&g["name"]), g["count"].as_i64().unwrap()))
        .collect();
    assert_eq!(
        groups,
        [
            ("In Progress".into(), 1),
            ("Todo".into(), 2),
            ("Backlog".into(), 1)
        ]
    );

    let first = s.ada.get(&format!("{}/issues?limit=3", s.base)).await;
    let cursor = text(&first["next_cursor"]);
    let second = s
        .ada
        .get(&format!("{}/issues?limit=3&cursor={cursor}", s.base))
        .await;
    assert_eq!(titles(&second), ["Later one"]);
    assert!(second["next_cursor"].is_null());

    let active = s.ada.get(&format!("{}/issues?scope=active", s.base)).await;
    assert_eq!(active["total"], 3);
    // The query parameters carry the JSON saved views store.
    let list = |query: &[(&str, J)]| {
        let mut url = url::form_urlencoded::Serializer::new(String::new());
        for (name, value) in query {
            url.append_pair(name, &value.to_string());
        }
        format!("{}/issues?{}", s.base, url.finish())
    };
    let urgent_only = json!({ "clauses": [{ "f": "priority", "o": "is", "v": [1] }] });
    let urgent = s.ada.get(&list(&[("filter", urgent_only)])).await;
    assert_eq!(titles(&urgent), ["Urgent one"]);

    let by_priority =
        json!({ "grouping": "Priority", "ordering": "Title", "sub_grouping": "Status" });
    let grouped = s.ada.get(&list(&[("display", by_priority)])).await;
    assert_eq!(
        titles(&grouped),
        ["Urgent one", "Later one", "Low one", "Moved one"]
    );
    let keys: Vec<String> = grouped["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| text(&g["key"]))
        .collect();
    assert_eq!(
        keys,
        ["priority:1", "priority:2", "priority:4", "priority:0"]
    );
    assert_eq!(grouped["groups"][0]["parts"][0]["name"], "Todo");

    // Sub-issues follow their parent when the list is nested.
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&low["id"])),
            json!({ "parent_id": later["id"] }),
        )
        .await;
    let nested = json!({ "grouping": "None", "ordering": "Title", "nested": true });
    let family = s.ada.get(&list(&[("display", nested)])).await;
    assert_eq!(
        titles(&family),
        ["Later one", "Low one", "Moved one", "Urgent one"]
    );
    let paged = json!({ "grouping": "None", "ordering": "Priority", "nested": true });
    let first_two = format!("{}&limit=2", list(&[("display", paged.clone())]));
    let first_two = s.ada.get(&first_two).await;
    let rest = format!(
        "{}&cursor={}",
        list(&[("display", paged)]),
        text(&first_two["next_cursor"])
    );
    let rest = s.ada.get(&rest).await;
    assert_eq!(titles(&first_two), ["Urgent one", "Later one"]);
    assert_eq!(titles(&rest), ["Low one", "Moved one"]);
    let (status, _) = s
        .ada
        .call(Method::GET, &format!("{}/issues?filter=no", s.base), None)
        .await;
    assert_eq!(status, 400);
    let found = s.ada.get(&format!("{}/issues?q=low", s.base)).await;
    assert_eq!(titles(&found), ["Low one"]);
    let by_key = format!("{}/issues/{}", s.base, text(&low["identifier"]));
    assert_eq!(s.ada.get(&by_key).await["issue"]["title"], "Low one");
    let (status, _) = s
        .ada
        .call(
            Method::GET,
            &format!("{}/issues?cursor=nonsense", s.base),
            None,
        )
        .await;
    assert_eq!(status, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn changes_are_recorded_and_the_public_api_sees_them(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s.issue("Fix sync", 3).await;
    let path = format!("{}/issues/{}", s.base, text(&made["id"]));
    let me = s.ada.get(&format!("{}/directory", s.base)).await["me"]["user_id"].clone();
    let done = s.state("Done").await;

    let changed = s
        .ada
        .send(
            Method::PATCH,
            &path,
            json!({ "state_id": done, "assignee_id": me, "due_on": 20_000 }),
        )
        .await;
    assert_eq!(changed["state_id"], done.as_str());
    assert_eq!(changed["due_on"], 20_000);
    // `null` clears; an absent field stays.
    let cleared = s
        .ada
        .send(Method::PATCH, &path, json!({ "assignee_id": null }))
        .await;
    assert!(cleared["assignee_id"].is_null());
    assert_eq!(cleared["due_on"], 20_000);

    let detail = s.ada.get(&path).await;
    let moved = detail["activity"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["field"] == "state_id")
        .expect("the move is recorded");
    assert_eq!(
        (moved["from"].as_str(), moved["to"].as_str()),
        (Some("Todo"), Some("Done"))
    );

    // The engine's rules apply: a status of nowhere is refused.
    let (status, _) = s
        .ada
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "state_id": "00000000-0000-0000-0000-000000000009" })),
        )
        .await;
    assert_eq!(status, 422);

    let (status, public) = srv
        .call(
            Method::GET,
            &format!(
                "/api/v1/issues/{}?workspace={}",
                text(&made["id"]),
                s.workspace
            ),
            Some(s.ada.token()),
            None,
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(public["state"]["name"], "Done");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_description_changed_meanwhile_is_not_overwritten(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s.issue("Write it", 0).await;
    let path = format!("{}/issues/{}", s.base, text(&made["id"]));
    let user = s.ada.get(&format!("{}/directory", s.base)).await["me"]["user_id"].clone();
    let opened = s.ada.get(&path).await["description"].clone();
    assert_eq!(opened["lines"], json!([]));

    let lines = json!([
        { "kind": "heading1", "spans": [{ "text": "Plan" }] },
        { "kind": "paragraph", "spans": [
            { "text": "Ask " },
            { "text": "@ada", "mention": format!("u:{}", text(&user)) },
        ] },
    ]);
    let stale = json!([{ "kind": "paragraph", "spans": [{ "text": "stale edit" }] }]);
    let save = |lines: &J, base: &J| json!({ "lines": lines, "base_version": base });
    let saved = s
        .ada
        .send(
            Method::PUT,
            &format!("{path}/description"),
            save(&lines, &opened["version"]),
        )
        .await;
    assert_eq!(saved["lines"], lines);

    let (status, conflict) = s
        .ada
        .call(
            Method::PUT,
            &format!("{path}/description"),
            Some(save(&stale, &opened["version"])),
        )
        .await;
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["current"], saved);
    assert_eq!(s.ada.get(&path).await["description"], saved);
}

#[sqlx::test(migrations = "../../migrations")]
async fn comments_reactions_and_deleting(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s.issue("Talk", 0).await;
    let path = format!("{}/issues/{}", s.base, text(&made["id"]));

    let commented = s
        .ada
        .send(Method::POST, &format!("{path}/comments"), json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Seen", "bold": true }] }] }))
        .await;
    let comment = commented["comments"][0].clone();
    assert_eq!(
        comment["lines"][0]["spans"][0],
        json!({ "text": "Seen", "bold": true })
    );
    let react = json!({ "emoji": "👍", "comment_id": comment["id"] });
    let reacted = s
        .ada
        .send(Method::POST, &format!("{path}/reactions"), react.clone())
        .await;
    assert_eq!(
        reacted["comments"][0]["reactions"],
        json!([{ "emoji": "👍", "count": 1, "mine": true }])
    );
    let taken_back = s
        .ada
        .send(Method::POST, &format!("{path}/reactions"), react)
        .await;
    assert_eq!(taken_back["comments"][0]["reactions"], json!([]));
    let rewritten = json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Noted" }] }] });
    let edited = s
        .ada
        .send(
            Method::PUT,
            &format!("{path}/comments/{}", text(&comment["id"])),
            rewritten,
        )
        .await;
    assert_eq!(
        edited["comments"][0]["lines"][0]["spans"][0]["text"],
        "Noted"
    );
    let (status, gone) = s
        .ada
        .call(
            Method::DELETE,
            &format!("{path}/comments/{}", text(&comment["id"])),
            None,
        )
        .await;
    assert_eq!(status, 200, "{gone}");
    assert_eq!(gone["comments"], json!([]));

    let (status, deleted) = s.ada.call(Method::DELETE, &path, None).await;
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["deleted"], true);
    assert_eq!(s.ada.get(&format!("{}/issues", s.base)).await["total"], 0);
    let (status, back) = s
        .ada
        .call(Method::POST, &format!("{path}/restore"), None)
        .await;
    assert_eq!(status, 200, "{back}");
    assert_eq!(back["deleted"], false);
    assert_eq!(s.ada.get(&format!("{}/issues", s.base)).await["total"], 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_assignment_reaches_the_inbox(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let (status, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", s.workspace),
            Some(s.ada.token()),
            Some(json!({ "email": "alan@web.test", "role": 1, "team_id": s.team })),
        )
        .await;
    assert_eq!(status, 200, "{invited}");
    let alan = sign_in(&srv, "alan@web.test").await;
    let (status, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(alan.token()),
            Some(json!({ "token": invited["token"] })),
        )
        .await;
    assert_eq!(status, 200, "{joined}");
    let his = alan.get(&format!("{}/directory", s.base)).await["me"]["user_id"].clone();
    let made = s.issue("For Alan", 0).await;
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&made["id"])),
            json!({ "assignee_id": his }),
        )
        .await;

    let inbox = alan.get(&format!("{}/inbox", s.base)).await;
    assert_eq!(inbox["unread"], 1);
    let item = &inbox["items"][0];
    assert_eq!(item["title"], "For Alan");
    let one = format!("{}/inbox/{}", s.base, text(&item["id"]));
    // Someone else's notification is not there to be changed.
    let (status, _) = s
        .ada
        .call(Method::PUT, &one, Some(json!({ "read": true })))
        .await;
    assert_eq!(status, 404);
    assert_eq!(item["from_agent"], false);
    // Snoozed, it leaves until asked for.
    let later = json!({ "until": item["created_at"].as_i64().unwrap() + 86_400_000 });
    let snoozed = alan
        .send(Method::PUT, &format!("{one}/snooze"), later)
        .await;
    assert_eq!(
        (&snoozed["items"], &snoozed["snoozed"], &snoozed["unread"]),
        (&json!([]), &json!(1), &json!(0))
    );
    let all = alan.get(&format!("{}/inbox?snoozed=true", s.base)).await;
    assert!(all["items"][0]["snoozed_until"].is_i64());
    // An app that shows the snoozed keeps hearing of them after a change.
    let kept = alan
        .send(
            Method::PUT,
            &format!("{one}?snoozed=true"),
            json!({ "read": false }),
        )
        .await;
    assert_eq!(kept["items"].as_array().unwrap().len(), 1);
    alan.send(Method::PUT, &format!("{one}/snooze"), json!({}))
        .await;
    // Reading all up to a point leaves what arrived after it.
    let at = item["created_at"].as_i64().unwrap();
    let through = |at: i64| format!("{}/inbox/read-all?through={at}", s.base);
    let (_, earlier) = alan.call(Method::POST, &through(at - 1), None).await;
    assert_eq!(earlier["unread"], 1);
    let (_, since) = alan.call(Method::POST, &through(at), None).await;
    assert_eq!(since["unread"], 0);
    // His issue, so its changes are his activity, and he follows it.
    let activity = alan.get(&format!("{}/activity", s.base)).await;
    assert_eq!(activity[0]["change"]["field"], "assignee_id");
    let followed = alan
        .get(&format!("{}/issues?subscribed=true", s.base))
        .await;
    assert_eq!(followed["total"], 1);
    let read = alan.send(Method::PUT, &one, json!({ "read": true })).await;
    assert_eq!(read["unread"], 0);
    let (status, emptied) = alan.call(Method::DELETE, &one, None).await;
    assert_eq!(status, 200, "{emptied}");
    assert_eq!(emptied["items"], json!([]));
    // Deleted by mistake, it comes back as a row written again.
    let back = json!({ "writes": [{
        "action": "put",
        "model": "notification_state",
        "fields": {
            "notification_id": item["id"], "user_id": his, "archived_at": null,
        },
    }] });
    alan.send(Method::POST, &format!("{}/records", s.base), back)
        .await;
    let restored = alan.get(&format!("{}/inbox", s.base)).await;
    assert_eq!(restored["items"][0]["id"], item["id"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_event_stream_names_what_changed_and_ends_with_the_session(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let mut events = s
        .ada
        .request(Method::GET, &format!("{}/events", s.base), None)
        .await;
    assert_eq!(events.status(), 200);
    assert_eq!(events.headers()[header::CONTENT_TYPE], "text/event-stream");
    let mut seen = String::new();
    until(&mut events, &mut seen, "event: ready").await;
    s.issue("Live", 0).await;
    until(&mut events, &mut seen, "event: change").await;
    until(&mut events, &mut seen, "\"issue\"").await;

    s.ada.call(Method::POST, "/auth/sign-out", None).await;
    let ended = tokio::time::timeout(Duration::from_secs(10), async {
        while events.chunk().await.unwrap().is_some() {}
    });
    ended.await.expect("the stream ends");
}

#[sqlx::test(migrations = "../../migrations")]
async fn presence_reaches_the_others_and_not_oneself(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let (_, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", s.workspace),
            Some(s.ada.token()),
            Some(json!({ "email": "alan@web.test", "role": 1, "team_id": s.team })),
        )
        .await;
    let alan = sign_in(&srv, "alan@web.test").await;
    let (status, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(alan.token()),
            Some(json!({ "token": invited["token"] })),
        )
        .await;
    assert_eq!(status, 200, "{joined}");
    let issue = s.issue("Looked at", 0).await;
    let events = format!("{}/events", s.base);
    let mut hers = s.ada.request(Method::GET, &events, None).await;
    let mut his = alan.request(Method::GET, &events, None).await;
    let (mut ada_saw, mut alan_saw) = (String::new(), String::new());
    until(&mut hers, &mut ada_saw, "event: ready").await;
    until(&mut his, &mut alan_saw, "event: ready").await;

    let say = format!("{}/presence", s.base);
    let here = json!({ "issue_id": issue["id"], "typing": true });
    let (status, _) = alan.call(Method::POST, &say, Some(here)).await;
    assert_eq!(status, 204);
    until(&mut hers, &mut ada_saw, "event: presence").await;
    until(&mut hers, &mut ada_saw, "\"typing\":true").await;
    // His own is not told to him: the next thing he hears is a change.
    s.issue("After", 0).await;
    until(&mut his, &mut alan_saw, "event: change").await;
    assert!(!alan_saw.contains("event: presence"), "{alan_saw}");

    let unknown = json!({ "issue_id": uuid::Uuid::now_v7() });
    let (status, _) = alan.call(Method::POST, &say, Some(unknown)).await;
    assert_eq!(status, 404);

    // Taken out of the workspace, he is no longer heard.
    let records = format!("{}/records", s.base);
    let me = text(&alan.get("/session").await["account"]["id"]);
    let memberships = s
        .ada
        .get(&format!("{records}/membership?field=user_id&value={me}"))
        .await;
    let writes: Vec<J> = memberships["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({ "action": "delete", "model": "membership", "id": m["id"] }))
        .collect();
    s.ada
        .send(Method::POST, &records, json!({ "writes": writes }))
        .await;
    let here = json!({ "issue_id": issue["id"] });
    let (status, _) = alan.call(Method::POST, &say, Some(here)).await;
    assert_eq!(status, 403);
}

/// Read the stream until it has shown `wanted`.
async fn until(stream: &mut Response, seen: &mut String, wanted: &str) {
    let read = async {
        while !seen.contains(wanted) {
            let chunk = stream.chunk().await.unwrap().expect("the stream is open");
            seen.push_str(&String::from_utf8_lossy(&chunk));
        }
    };
    tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .unwrap_or_else(|_| panic!("no {wanted} in {seen}"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn issues_are_related_nested_and_copied(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let (one, two) = (s.issue("First", 2).await, s.issue("Second", 0).await);
    let path = |issue: &J| format!("{}/issues/{}", s.base, text(&issue["id"]));
    let relate = |kind: &str, other: &J| json!({ "kind": kind, "other": other["identifier"] });

    let detail = s
        .ada
        .send(
            Method::POST,
            &format!("{}/relations", path(&one)),
            relate("blocked_by", &two),
        )
        .await;
    assert_eq!(detail["relations"][0]["kind"], "blocked_by");
    let other_side = s.ada.get(&path(&two)).await;
    assert_eq!(other_side["relations"][0]["kind"], "blocks");

    // One relation per pair, and none with itself.
    for body in [relate("related", &two), relate("related", &one)] {
        let (status, answer) = s
            .ada
            .call(
                Method::POST,
                &format!("{}/relations", path(&one)),
                Some(body),
            )
            .await;
        assert_eq!(status, 400, "{answer}");
    }
    let relation = text(&detail["relations"][0]["id"]);
    let detail = s
        .ada
        .call(
            Method::DELETE,
            &format!("{}/relations/{relation}", path(&one)),
            None,
        )
        .await
        .1;
    assert_eq!(detail["relations"], json!([]));

    // A duplicate is closed.
    let detail = s
        .ada
        .send(
            Method::POST,
            &format!("{}/relations", path(&two)),
            relate("duplicate_of", &one),
        )
        .await;
    let closed = detail["issue"]["state_id"].clone();
    assert_ne!(closed, two["state_id"]);

    // A parent cannot become its own descendant.
    let child = s
        .ada
        .send(
            Method::PATCH,
            &path(&two),
            json!({ "parent_id": one["id"] }),
        )
        .await;
    assert_eq!(child["parent_id"], one["id"]);
    for parent in [&two["id"], &one["id"]] {
        let (status, answer) = s
            .ada
            .call(
                Method::PATCH,
                &path(&one),
                Some(json!({ "parent_id": parent })),
            )
            .await;
        assert_eq!(status, 400, "{answer}");
    }

    let copy = s
        .ada
        .send(
            Method::POST,
            &format!("{}/duplicate", path(&one)),
            json!({}),
        )
        .await;
    assert_eq!(copy["title"], "Copy of First");
    assert_eq!(copy["priority"], 2);
    assert_ne!(copy["number"], one["number"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_moves_to_another_team_with_what_hangs_off_it(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, design) = two_teams(&srv).await;
    let (one, two) = (s.issue("Moving", 2).await, s.issue("Stays", 0).await);
    let path = |issue: &J| format!("{}/issues/{}", s.base, text(&issue["id"]));
    let child = s
        .ada
        .send(
            Method::POST,
            &format!("{}/issues", s.base),
            json!({ "team_id": s.team, "title": "Part", "parent_id": one["id"] }),
        )
        .await;
    s.ada
        .send(
            Method::POST,
            &format!("{}/comments", path(&one)),
            json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Kept" }] }] }),
        )
        .await;
    s.ada
        .send(
            Method::POST,
            &format!("{}/relations", path(&one)),
            json!({ "kind": "blocked_by", "other": two["identifier"] }),
        )
        .await;
    let to = |team: &str| Some(json!({ "team_id": team }));
    let moving = format!("{}/move", path(&one));

    // Not into a team one cannot read, nor into the one it is in.
    let (status, answer) = alan.call(Method::POST, &moving, to(&design)).await;
    assert_eq!(status, 404, "{answer}");
    let (status, answer) = s.ada.call(Method::POST, &moving, to(&s.team)).await;
    assert_eq!(status, 400, "{answer}");

    let moved = s
        .ada
        .send(Method::POST, &moving, json!({ "team_id": design }))
        .await;
    assert_eq!(moved["team_id"], json!(design));
    assert!(text(&moved["identifier"]).starts_with("DES-"), "{moved}");
    assert_eq!(moved["title"], "Moving");
    assert_eq!(moved["priority"], 2);
    let detail = s.ada.get(&path(&moved)).await;
    assert_eq!(
        detail["comments"][0]["lines"][0]["spans"][0]["text"],
        "Kept"
    );
    assert_eq!(detail["children"][0]["id"], child["id"]);
    assert_eq!(detail["relations"][0]["kind"], "blocked_by");
    let other_side = s.ada.get(&path(&two)).await;
    assert_eq!(other_side["relations"][0]["kind"], "blocks");
    let (status, answer) = s.ada.call(Method::GET, &path(&one), None).await;
    assert_eq!(status, 404, "{answer}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn cycles_are_listed_with_their_progress(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s
        .ada
        .send(
            Method::POST,
            &format!("{}/records", s.base),
            json!({ "writes": [{ "action": "insert", "model": "cycle", "fields": { "team_id": s.team, "number": 1, "name": "First", "starts_at": 100, "ends_at": 113 } }] }),
        )
        .await;
    let cycle = text(&made["ids"][0]);
    let issue = s.issue("In it", 0).await;
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&issue["id"])),
            json!({ "cycle_id": cycle, "state_id": s.state("In Progress").await }),
        )
        .await;
    let path = format!("{}/cycles?team={}", s.base, s.team);
    let listed = s.ada.get(&path).await;
    assert_eq!(listed[0]["name"], "First");
    assert_eq!(listed[0]["progress"], json!({ "total": 1, "done": 0 }));
    assert_eq!(listed[0]["started"], 1);
    assert_eq!(listed[0]["points"], json!({ "total": 0, "done": 0 }));

    // What is left moves into a cycle that follows, made for it.
    let act = |path: String| format!("{}/cycles/{path}", s.base);
    let rolled = s
        .ada
        .send(Method::POST, &act(format!("{cycle}/rollover")), json!({}))
        .await;
    assert_eq!(
        (&rolled["name"], &rolled["moved"]),
        (&json!("Cycle 2"), &json!(1))
    );
    let listed = s.ada.get(&path).await;
    assert_eq!(
        (&listed[1]["starts_on"], &listed[1]["ends_on"]),
        (&json!(114), &json!(127))
    );
    assert_eq!(listed[1]["progress"]["total"], 1);
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            &act(format!("{cycle}/rollover")),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, 400);

    // Started early, the next one cuts the running one short.
    let next = text(&rolled["cycle_id"]);
    let start = act(format!("{next}/start"));
    let (status, _) = s
        .ada
        .call(Method::POST, &start, Some(json!({ "today": 100 })))
        .await;
    assert_eq!(status, 400);
    let (status, _) = s
        .ada
        .call(Method::POST, &start, Some(json!({ "today": 107 })))
        .await;
    assert_eq!(status, 204);
    let listed = s.ada.get(&path).await;
    assert_eq!(listed[0]["ends_on"], 106);
    assert_eq!(listed[1]["starts_on"], 107);
}

/// What the frame of the app shows is what the screens behind it list.
async fn frame_agrees(who: &Browser<'_>, base: &str, team: &str) -> J {
    let shell = who.get(&format!("{base}/shell")).await;
    let inbox = who.get(&format!("{base}/inbox")).await;
    assert_eq!(shell["unread"], inbox["unread"], "{shell}");
    let queue = who.get(&format!("{base}/teams/{team}/triage")).await;
    if queue["enabled"] == true {
        let waiting = queue["waiting"].as_array().unwrap().len();
        assert_eq!(shell["triage"][team], waiting, "{shell}");
    } else {
        assert!(shell["triage"][team].is_null(), "{shell}");
    }
    shell
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_frame_of_the_app_is_counted_in_one_answer(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, _) = two_teams(&srv).await;
    let empty = frame_agrees(&alan, &s.base, &s.team).await;
    assert_eq!(
        empty,
        json!({ "unread": 0, "triage": {}, "drafts": 0, "views": [] })
    );

    let me = alan.get("/session").await["account"]["id"].clone();
    let records = format!("{}/records", s.base);
    let writes = json!({ "writes": [
        { "action": "insert", "model": "view",
          "fields": { "name": "Mine alone", "owner_id": me, "shared": false, "filter": "{}" } },
        { "action": "insert", "model": "saved_draft",
          "fields": { "user_id": me, "data": "{}", "updated_at": 1 } },
    ] });
    alan.send(Method::POST, &records, writes).await;
    // Assigned by someone else: unread in his inbox.
    let made = s.issue("For Alan", 0).await;
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&made["id"])),
            json!({ "assignee_id": me }),
        )
        .await;
    let shell = frame_agrees(&alan, &s.base, &s.team).await;
    assert_eq!(shell["unread"], 1, "{shell}");
    assert_eq!(shell["drafts"], 1, "{shell}");
    assert_eq!(shell["views"][0]["name"], "Mine alone", "{shell}");
    // Nobody else is told of his view or his draft.
    let hers = frame_agrees(&s.ada, &s.base, &s.team).await;
    assert_eq!(hers["views"], json!([]), "{hers}");
    assert_eq!(hers["drafts"], 0, "{hers}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn triaged_issues_wait_until_someone_decides(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let records = format!("{}/records", s.base);
    let issue = s.issue("From outside", 0).await;
    let writes = json!({ "writes": [
        { "action": "put", "model": "team_triage", "fields": { "team_id": s.team, "enabled": true, "require_priority": true } },
        { "action": "put", "model": "issue_triage", "fields": { "team_id": s.team, "issue_id": issue["id"] } },
    ] });
    s.ada.send(Method::POST, &records, writes).await;
    let queue = format!("{}/teams/{}/triage", s.base, s.team);
    let listed = s.ada.get(&queue).await;
    assert_eq!(listed["waiting"][0]["issue"]["title"], "From outside");
    let counted = frame_agrees(&s.ada, &s.base, &s.team).await;
    assert_eq!(counted["triage"][&s.team], 1);
    let list = format!("{}/issues", s.base);
    assert_eq!(s.ada.get(&list).await["total"], 0);

    let decide = format!("{list}/{}/triage", text(&issue["id"]));
    let put_off = s
        .ada
        .send(
            Method::POST,
            &decide,
            json!({ "action": "snooze", "days": 2 }),
        )
        .await;
    assert_eq!(put_off["issue"]["title"], "From outside");
    let listed = s.ada.get(&queue).await;
    assert_eq!(
        (&listed["waiting"], &listed["snoozed"]),
        (&json!([]), &json!(1))
    );
    // Put off: not counted.
    let counted = frame_agrees(&s.ada, &s.base, &s.team).await;
    assert_eq!(counted["triage"][&s.team], 0);

    let (status, refused) = s
        .ada
        .call(Method::POST, &decide, Some(json!({ "action": "decline" })))
        .await;
    assert_eq!(status, 400, "{refused}");
    let path = format!("{list}/{}", text(&issue["id"]));
    s.ada
        .send(Method::PATCH, &path, json!({ "priority": 2 }))
        .await;
    let why = json!({ "action": "decline", "comment": [{ "kind": "paragraph", "spans": [{ "text": "Not ours" }] }] });
    let declined = s.ada.send(Method::POST, &decide, why).await;
    assert_eq!(declined["issue"]["state_id"], s.state("Canceled").await);
    assert_eq!(
        declined["comments"][0]["lines"][0]["spans"][0]["text"],
        "Not ours"
    );
    assert_eq!(s.ada.get(&list).await["total"], 1);

    // Deleted issues are listed for restoring.
    s.ada.call(Method::DELETE, &path, None).await;
    let archive = s
        .ada
        .get(&format!("{}/teams/{}/archive", s.base, s.team))
        .await;
    assert_eq!(archive["deleted"][0]["issue"]["title"], "From outside");
    assert_eq!(archive["kept_days"], 30);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_is_filed_with_sub_issues_and_a_schedule(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let lines = s
        .ada
        .send(
            Method::POST,
            "/text/lines",
            json!({ "markdown": "## Steps\n- one" }),
        )
        .await;
    assert_eq!(lines["lines"][0]["kind"], "heading2");
    let back = s
        .ada
        .send(Method::POST, "/text/markdown", lines.clone())
        .await;
    assert!(text(&back["markdown"]).contains("## Steps"));
    let chart = s
        .ada
        .send(
            Method::POST,
            "/text/diagram",
            json!({ "source": "graph LR\nA[Start] --> B{Ready?}" }),
        )
        .await;
    assert_eq!(chart["boxes"][1]["shape"], "choice");
    assert_eq!(chart["lines"][0]["arrow"], true);
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            "/text/diagram",
            Some(json!({ "source": "graph TD\n--> nowhere" })),
        )
        .await;
    assert_eq!(status, 400);

    let made = s
        .ada
        .send(
            Method::POST,
            &format!("{}/issues", s.base),
            json!({ "team_id": s.team, "title": "Weekly", "description": lines["lines"],
                    "estimate": 3, "sub_issues": ["First", "  ", "Second"],
                    "repeat": { "unit": 1, "every": 1 } }),
        )
        .await;
    assert_eq!(made["sub_issues"], json!({ "total": 2, "done": 0 }));
    assert!(made["due_on"].is_i64());
    let series = s
        .ada
        .get(&format!("{}/records/recurring_issue", s.base))
        .await;
    let rule = &series["rows"][0];
    assert_eq!(
        (&rule["title"], &rule["last_due"]),
        (&json!("Weekly"), &made["due_on"])
    );
    assert!(text(&rule["description"]).contains("## Steps"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_file_is_imported_measured_and_exported(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let import = format!("{}/import", s.base);
    let csv = "Title,Status,Priority,Estimate,Labels,Due Date\n\
               First,Done,Urgent,3,\"bug, new\",2026-03-31\n\
               =HYPERLINK(1),Nowhere,High,x,bug,31/03/2026\n\
               ,Todo,,,,\n";
    let body = |dry_run: bool| json!({ "team_id": s.team, "csv": csv, "dry_run": dry_run });
    let report = s.ada.send(Method::POST, &import, body(true)).await;
    assert_eq!((&report["rows"], &report["ready"]), (&json!(3), &json!(2)));
    assert_eq!(report["columns"][0], "title");
    assert_eq!(report["new_labels"], json!(["bug", "new"]));
    // The status, the estimate, the date and the missing title.
    assert_eq!(report["problems"].as_array().unwrap().len(), 4, "{report}");
    let list = format!("{}/issues", s.base);
    assert_eq!(s.ada.get(&list).await["total"], 0);

    let done = s.ada.send(Method::POST, &import, body(false)).await;
    assert_eq!(done["created"].as_array().unwrap().len(), 2);
    let listed = s.ada.get(&list).await;
    assert_eq!(listed["total"], 2);
    // A second file lands before the first's issues, in its own order.
    let more = json!({ "team_id": s.team, "csv": "title\nA\nB\nC\n", "dry_run": false });
    let second = s.ada.send(Method::POST, &import, more).await;
    let manual = url::form_urlencoded::byte_serialize(
        json!({ "grouping": "None", "ordering": "Manual" })
            .to_string()
            .as_bytes(),
    )
    .collect::<String>();
    let ordered = s.ada.get(&format!("{list}?display={manual}")).await;
    let titles: Vec<&J> = ordered["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &i["title"])
        .collect();
    assert_eq!(titles[..3], [&json!("A"), &json!("B"), &json!("C")]);
    for id in second["created"].as_array().unwrap() {
        let path = format!("{list}/{}", text(id));
        s.ada.call(Method::DELETE, &path, None).await;
    }

    let insights = s
        .ada
        .get(&format!("{}/insights?by=Priority&measure=estimate", s.base))
        .await;
    assert_eq!(
        (&insights["issues"], &insights["value"]),
        (&json!(2), &json!(3.0))
    );
    assert_eq!(insights["bars"][0]["name"], "Urgent");
    // A second grouping cuts each bar into parts that add up to it.
    let stacked = s
        .ada
        .get(&format!("{}/insights?by=Priority&segment=Status", s.base))
        .await;
    let first = &stacked["bars"][0];
    assert_eq!(first["parts"][0]["issues"], first["issues"], "{stacked}");
    let known = stacked["segments"].as_array().unwrap();
    assert!(
        known.iter().any(|g| g["key"] == first["parts"][0]["key"]),
        "{stacked}"
    );
    // Medians do not add up, so they are not cut.
    let medians = s
        .ada
        .get(&format!(
            "{}/insights?by=Priority&segment=Status&measure=lead_time",
            s.base
        ))
        .await;
    assert_eq!(medians["segments"], json!([]));
    let by_label = s.ada.get(&format!("{}/insights?by=Label", s.base)).await;
    assert_eq!(by_label["bars"][0]["issues"], 2, "{by_label}");
    let trend = insights["trend"].as_array().unwrap();
    assert_eq!(trend.last().unwrap()["created"], 2);

    let file = s
        .ada
        .request(Method::GET, &format!("{}/export", s.base), None)
        .await;
    assert_eq!(file.headers()["content-type"], "text/csv; charset=utf-8");
    let file = file.text().await.unwrap();
    assert!(file.starts_with("\"ID\",\"Team\",\"Title\""), "{file}");
    // What would run in a spreadsheet is written so that it does not.
    assert!(file.contains("\"'=HYPERLINK(1)\""), "{file}");
    assert!(file.contains("\"2026-03-31\""), "{file}");

    // A project's course, day by day.
    let project = s
        .ada
        .send(
            Method::POST,
            &format!("{}/records", s.base),
            json!({ "writes": [{ "action": "insert", "model": "project", "fields": { "name": "P", "summary": "", "color": "#000000" } }] }),
        )
        .await;
    let id = text(&project["ids"][0]);
    let issue = text(&done["created"][0]);
    s.ada
        .send(
            Method::PATCH,
            &format!("{list}/{issue}"),
            json!({ "project_id": id }),
        )
        .await;
    let course = s
        .ada
        .get(&format!("{}/progress?project={id}", s.base))
        .await;
    let today = course["days"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(
        (&today["scope"], &today["completed"]),
        (&json!(1), &json!(1))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_is_handed_to_an_agent_and_only_to_an_agent(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let agent = s
        .ada
        .send(
            Method::POST,
            &format!("/core/workspaces/{}/agents", s.workspace),
            json!({ "name": "Scout" }),
        )
        .await;
    let ws = &s.workspace;
    let directory = s.ada.get(&format!("/workspaces/{ws}/directory")).await;
    let human = directory["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["is_agent"] == false)
        .unwrap();
    let made = s
        .ada
        .send(
            Method::POST,
            &format!("/workspaces/{ws}/issues"),
            json!({ "team_id": s.team, "title": "For the agent",
                "delegate_agent_id": agent["agent_id"] }),
        )
        .await;
    assert_eq!(made["delegate_agent_id"], agent["agent_id"]);
    let path = format!("/workspaces/{ws}/issues/{}", text(&made["id"]));
    let cleared = s
        .ada
        .send(Method::PATCH, &path, json!({ "delegate_agent_id": null }))
        .await;
    assert_eq!(cleared["delegate_agent_id"], J::Null);
    let (status, _) = s
        .ada
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "delegate_agent_id": human["id"] })),
        )
        .await;
    assert_eq!(status, 422);
}

#[sqlx::test(migrations = "../../migrations")]
async fn sub_issues_are_put_in_order_by_hand(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let parent = s.issue("Whole", 0).await;
    let mut parts = vec![];
    for title in ["one", "two", "three"] {
        let part = s
            .ada
            .send(
                Method::POST,
                &format!("{}/issues", s.base),
                json!({ "team_id": s.team, "title": title, "parent_id": parent["id"] }),
            )
            .await;
        parts.push(text(&part["id"]));
    }
    let place = |id: &str| format!("{}/issues/{id}/position", s.base);
    let order = |detail: &J| -> Vec<String> {
        let children = detail["children"].as_array().unwrap();
        children.iter().map(|c| text(&c["title"])).collect()
    };
    let moved = s
        .ada
        .send(
            Method::PUT,
            &place(&parts[2]),
            json!({ "before": parts[1] }),
        )
        .await;
    assert_eq!(order(&moved), ["one", "three", "two"]);
    let moved = s.ada.send(Method::PUT, &place(&parts[0]), json!({})).await;
    assert_eq!(order(&moved), ["three", "two", "one"]);
    let (status, _) = s
        .ada
        .call(Method::PUT, &place(&text(&parent["id"])), Some(json!({})))
        .await;
    assert_eq!(status, 400);

    // A card dropped in a column is ordered among those shown with it.
    let rank = format!("{}/issues/{}/rank", s.base, parts[1]);
    let (status, _) = s
        .ada
        .call(
            Method::PUT,
            &rank,
            Some(json!({ "others": [parts[2], parts[0]], "index": 1 })),
        )
        .await;
    assert_eq!(status, 204);
    let detail = s
        .ada
        .get(&format!("{}/issues/{}", s.base, text(&parent["id"])))
        .await;
    assert_eq!(order(&detail), ["three", "two", "one"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_that_exists_is_made_to_repeat(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let issue = s.issue("Water the plants", 2).await;
    let path = format!("{}/issues/{}/repeat", s.base, text(&issue["id"]));
    // Day 20784 was a Friday; weekly, the next one is a week on.
    let detail = s
        .ada
        .send(
            Method::POST,
            &path,
            json!({ "unit": 1, "every": 1, "today": 20_784 }),
        )
        .await;
    assert_eq!(detail["issue"]["due_on"], 20_791);
    let series = s
        .ada
        .get(&format!("{}/records/recurring_issue", s.base))
        .await;
    let row = &series["rows"][0];
    assert_eq!(
        (&row["title"], &row["priority"], &row["last_due"]),
        (&json!("Water the plants"), &json!(2), &json!(20_791))
    );
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            &path,
            Some(json!({ "unit": 9, "every": 1, "today": 20_784 })),
        )
        .await;
    assert_eq!(status, 422);
}

#[test]
fn the_committed_row_types_are_the_models() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/api/records.gen.ts"
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap_or_default(),
        server::web::records::typescript::types(),
        "run `bun run api` in apps/web"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn records_are_read_and_written_with_the_engines_rules(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let records = format!("{}/records", s.base);
    let write = |writes: J| json!({ "writes": writes });
    let made = s
        .ada
        .send(
            Method::POST,
            &records,
            write(json!([
                { "action": "insert", "model": "cycle",
                  "fields": { "team_id": s.team, "name": "First", "starts_at": 100, "ends_at": 113 } },
                { "action": "insert", "model": "document",
                  "fields": { "team_id": s.team, "title": "Notes",
                              "content": [{ "kind": "paragraph", "spans": [{ "text": "one" }] }] } },
                { "action": "put", "model": "team_estimate", "fields": { "team_id": s.team, "scale": 1 } },
            ])),
        )
        .await;
    let ids = made["ids"].as_array().unwrap();
    let cycles = s
        .ada
        .get(&format!("{records}/cycle?field=team_id&value={}", s.team))
        .await;
    // The engine numbers cycles; what was not said is filled in.
    assert_eq!(cycles["rows"][0]["number"], 1);
    assert_eq!(cycles["rows"][0]["id"], ids[0]);

    // Putting the same singleton again changes the one row.
    s.ada
        .send(
            Method::POST,
            &records,
            write(json!([{ "action": "put", "model": "team_estimate",
                           "fields": { "team_id": s.team, "scale": 2 } }])),
        )
        .await;
    let estimates = s.ada.get(&format!("{records}/team_estimate")).await;
    assert_eq!(estimates["rows"].as_array().unwrap().len(), 1);
    assert_eq!(estimates["rows"][0]["scale"], 2);

    // Several listings in one answer, in the order asked, each as it is asked alone.
    let of = format!("team_estimate,cycle:team_id:{},team_estimate", s.team);
    let many = s.ada.get(&format!("{records}?of={of}")).await;
    assert_eq!(many["listings"].as_array().unwrap().len(), 3);
    assert_eq!(many["listings"][0], estimates);
    assert_eq!(many["listings"][1], cycles);
    assert_eq!(many["listings"][2], estimates);
    for (of, expected) in [
        ("label,nothing".to_string(), 404),
        (format!("label:colour:{}", s.team), 400),
        ("cycle:team_id".to_string(), 400),
        ("cycle:team_id:soon".to_string(), 400),
        (vec!["label"; 21].join(","), 400),
    ] {
        let path = format!("{records}?of={of}");
        let (status, refused) = s.ada.call(Method::GET, &path, None).await;
        assert_eq!(status, expected, "{of}: {refused}");
    }

    // A text is replaced only from the version that stands.
    let document = format!("{records}/document?field=id&value={}", text(&ids[1]));
    let version = s.ada.get(&document).await["rows"][0]["content"]["version"].clone();
    let replace = |text: &str| {
        write(
            json!([{ "action": "text", "model": "document", "id": ids[1], "field": "content",
                       "lines": [{ "kind": "paragraph", "spans": [{ "text": text }] }],
                       "base_version": version }]),
        )
    };
    let written = s.ada.send(Method::POST, &records, replace("two")).await;
    assert_eq!(
        written["versions"][0],
        s.ada.get(&document).await["rows"][0]["content"]["version"]
    );
    let (status, _) = s
        .ada
        .call(Method::POST, &records, Some(replace("three")))
        .await;
    assert_eq!(status, 409);
    assert_eq!(
        s.ada.get(&document).await["rows"][0]["content"]["lines"][0]["spans"][0]["text"],
        "two"
    );

    // All or nothing, and the engine refuses what it refuses everyone.
    let (status, refused) = s
        .ada
        .call(
            Method::POST,
            &records,
            Some(write(json!([
                { "action": "insert", "model": "label", "fields": { "name": "Kept?", "color": "#fff" } },
                { "action": "insert", "model": "issue_history",
                  "fields": { "team_id": s.team, "issue_id": s.team, "field": "title" } },
            ]))),
        )
        .await;
    assert_eq!(status, 422, "{refused}");
    assert_eq!(
        s.ada.get(&format!("{records}/label")).await["rows"],
        json!([])
    );
    for (path, expected) in [
        ("nothing", 404),
        (
            "label?field=colour&value=00000000-0000-0000-0000-000000000000",
            400,
        ),
    ] {
        let (status, _) = s
            .ada
            .call(Method::GET, &format!("{records}/{path}"), None)
            .await;
        assert_eq!(status, expected, "{path}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn teams_are_created_with_their_statuses(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s
        .ada
        .send(
            Method::POST,
            &format!("{}/teams", s.base),
            json!({ "name": "Design", "key": "des" }),
        )
        .await;
    assert_eq!(made["key"], "DES");
    let directory = s.ada.get(&format!("{}/directory", s.base)).await;
    let design = directory["teams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == made["id"])
        .unwrap();
    assert_eq!(design["states"].as_array().unwrap().len(), 5);
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            &format!("{}/teams", s.base),
            Some(json!({ "name": "Again", "key": "DES" })),
        )
        .await;
    assert_eq!(status, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn administration_takes_the_cookie_with_the_same_proof(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let path = format!("/core/workspaces/{}/tokens", s.workspace);
    let made = s
        .ada
        .send(
            Method::POST,
            &path,
            json!({ "name": "laptop", "scopes": "read" }),
        )
        .await;
    assert!(text(&made["token"]).starts_with("pat_"));
    assert!(s.ada.get(&path).await.to_string().contains("laptop"));

    let url = format!("{}/api/web{path}", srv.base);
    let body = json!({ "name": "forged", "scopes": "read" });
    // The cookie alone is not enough to write, and a bearer token is not accepted here at all.
    let no_proof = srv
        .http
        .post(&url)
        .header(header::COOKIE, &s.ada.cookie)
        .json(&body);
    assert_eq!(no_proof.send().await.unwrap().status(), 403);
    let bearer = srv
        .http
        .post(&url)
        .header("x-tracklet-web", "1")
        .bearer_auth(s.ada.token())
        .json(&body);
    assert_eq!(bearer.send().await.unwrap().status(), 401);
    // Nothing else of the account routes is exposed there.
    let (status, _) = s
        .ada
        .call(Method::POST, "/core/auth/dev-login", Some(json!({})))
        .await;
    assert_eq!(status, 404);
}

#[test]
fn the_committed_description_is_the_servers() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/web/openapi.json");
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(
        committed,
        server::web::openapi_json(),
        "run `bun run api` in apps/web"
    );
}

/// An app that gets no answer sends the same request again: nothing happens twice.
#[sqlx::test(migrations = "../../migrations")]
async fn a_repeated_write_happens_once(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let twice = async |method: Method, path: String, key: &str, body: J| {
        let mut answers = vec![];
        for _ in 0..2 {
            let r = s
                .ada
                .keyed(method.clone(), &path, key, Some(body.clone()))
                .await;
            assert_eq!(r.status(), 200, "{method} {path}");
            answers.push(r.json::<J>().await.unwrap());
        }
        answers
    };
    let key = |n: u8| format!("0b6e0a52-3f4e-4c1a-9d2b-1f6a7c8d9e0{n}");
    let issues = format!("{}/issues", s.base);

    // With the key alone, and with an id of the app's own.
    let made = twice(
        Method::POST,
        issues.clone(),
        &key(1),
        json!({ "team_id": s.team, "title": "Once", "sub_issues": ["part"] }),
    )
    .await;
    assert_eq!(made[0]["id"], made[1]["id"]);
    let chosen = "5f0c4a1e-8d2b-4b7a-9c3e-2a6f1d8b4c70";
    let own = twice(
        Method::POST,
        issues.clone(),
        &key(2),
        json!({ "id": chosen, "team_id": s.team, "title": "Mine" }),
    )
    .await;
    assert_eq!(
        (text(&own[0]["id"]), text(&own[1]["id"])),
        (chosen.into(), chosen.into())
    );
    // The same id again under another key, as after the keys were forgotten.
    let late = twice(
        Method::POST,
        issues.clone(),
        &key(3),
        json!({ "id": chosen, "team_id": s.team, "title": "Mine" }),
    )
    .await;
    assert_eq!(late[0]["identifier"], own[0]["identifier"]);
    let listed = s.ada.get(&issues).await;
    assert_eq!(listed["total"], 3, "{listed}");

    let issue = format!("{issues}/{chosen}");
    let comment = json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Hi" }] }] });
    let said = twice(Method::POST, format!("{issue}/comments"), &key(4), comment).await;
    assert_eq!(said[1]["comments"].as_array().unwrap().len(), 1);
    // A reaction is toggled: a repeat must not take it back.
    let reacted = twice(
        Method::POST,
        format!("{issue}/reactions"),
        &key(5),
        json!({ "emoji": "👍" }),
    )
    .await;
    assert_eq!(reacted[1]["reactions"][0]["count"], 1, "{}", reacted[1]);

    let changed = twice(
        Method::PATCH,
        issue.clone(),
        &key(6),
        json!({ "priority": 1 }),
    )
    .await;
    assert_eq!(changed[1]["priority"], 1);
    let activity = s.ada.get(&issue).await["activity"].clone();
    let priorities = activity
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["field"] == "priority")
        .count();
    assert_eq!(priorities, 1, "{activity}");

    // No key: each request is a change of its own.
    s.issue("Twice", 0).await;
    s.issue("Twice", 0).await;
    assert_eq!(s.ada.get(&issues).await["total"], 5);
    let refused = s
        .ada
        .keyed(
            Method::PATCH,
            &issue,
            "again",
            Some(json!({ "priority": 2 })),
        )
        .await;
    assert_eq!(refused.status(), 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_app_older_than_the_server_answers_is_told_to_update(pool: PgPool) {
    let srv = support::server(pool, |c| {
        c.dev_auth = true;
        c.min_apps.ios = server::config::AppVersion::parse("1.2.0");
    })
    .await
    .0;
    let ask = |path: &str, app: Option<&str>| {
        let mut r = srv.http.get(format!("{}/api/web{path}", srv.base));
        if let Some(app) = app {
            r = r.header("x-tracklet-client", app);
        }
        r.send()
    };
    for path in ["/auth/options", "/session", "/core/auth/dev-login"] {
        let old = ask(path, Some("ios/1.1.0")).await.unwrap();
        assert_eq!(old.status(), 426, "{path}");
        assert_eq!(old.json::<J>().await.unwrap()["error"], "update required");
    }
    for app in [Some("ios/1.2.0"), Some("android/0.1"), None] {
        let answer = ask("/auth/options", app).await.unwrap();
        assert_eq!(answer.status(), 200, "{app:?}");
    }
}

/// An installed app: no cookie, no origin, its session as a bearer token.
async fn app_sign_in(srv: &Srv, email: &str, device: &str) -> String {
    let r = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email, "device": device }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(!r.headers().contains_key(header::SET_COOKIE));
    text(&r.json::<J>().await.unwrap()["token"])
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_installed_app_signs_in_with_a_token_a_browser_never_sees(pool: PgPool) {
    let srv = serve(pool.clone()).await;
    let s = seeded(&srv).await;
    let url = |path: &str| format!("{}/api/web{path}", srv.base);
    let phone = app_sign_in(&srv, "ada@web.test", "  Ada's iPhone ").await;

    // The token reads and writes without a cookie or any other proof.
    let read = srv.http.get(url("/session")).bearer_auth(&phone);
    let read = read.send().await.unwrap();
    assert_eq!(read.status(), 200);
    assert!(read.json::<J>().await.unwrap().get("token").is_none());
    let write = srv
        .http
        .post(url(&format!("{}/issues", s.base)))
        .bearer_auth(&phone)
        .json(&json!({ "team_id": s.team, "title": "From the phone" }));
    assert_eq!(write.send().await.unwrap().status(), 200);

    // Administration, upload links included, takes the same token; a personal token takes none of it.
    let tokens = format!("/core/workspaces/{}/tokens", s.workspace);
    let made = srv
        .http
        .post(url(&tokens))
        .bearer_auth(&phone)
        .json(&json!({ "name": "cli" }))
        .send()
        .await
        .unwrap();
    assert_eq!(made.status(), 200);
    let personal = text(&made.json::<J>().await.unwrap()["token"]);
    for path in ["/session", tokens.as_str()] {
        let refused = srv.http.get(url(path)).bearer_auth(&personal);
        assert_eq!(refused.send().await.unwrap().status(), 401, "{path}");
    }

    // A page naming a device is still given a cookie: its scripts must not read the session.
    let page = srv
        .http
        .post(url("/auth/dev"))
        .header("x-tracklet-web", "1")
        .header(header::ORIGIN, &srv.base)
        .json(&json!({ "email": "ada@web.test", "device": "Not a phone" }))
        .send()
        .await
        .unwrap();
    assert!(page.headers().contains_key(header::SET_COOKIE));
    assert!(page.json::<J>().await.unwrap().get("token").is_none());

    // A session in use is renewed when it belongs to a device, and only then.
    sqlx::query(
        "UPDATE api_tokens SET expires_at = now() + interval '1 day', last_used_at = NULL
         WHERE kind = 'session'",
    )
    .execute(&pool)
    .await
    .unwrap();
    s.ada.get("/session").await;
    srv.http
        .get(url("/session"))
        .bearer_auth(&phone)
        .send()
        .await
        .unwrap();
    let renewed: Vec<(String,)> =
        sqlx::query_as("SELECT name FROM api_tokens WHERE expires_at > now() + interval '80 days'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(renewed, [("Ada's iPhone".to_string(),)]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_lost_phone_is_signed_out_from_another_device(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let phone = app_sign_in(&srv, "ada@web.test", "Phone").await;
    let url = |path: &str| format!("{}/api/web{path}", srv.base);

    let devices = s.ada.get("/devices").await;
    let devices = devices.as_array().unwrap();
    assert_eq!(devices.len(), 2);
    let of = |name: &str| devices.iter().find(|d| d["name"] == name).unwrap();
    assert_eq!(of("")["current"], true);
    assert_eq!(of("Phone")["current"], false);
    let lost = text(&of("Phone")["id"]);

    // Someone else's session is not theirs to end.
    let alan = app_sign_in(&srv, "alan@web.test", "Other").await;
    let stolen = srv
        .http
        .delete(url(&format!("/devices/{lost}")))
        .bearer_auth(&alan);
    assert_eq!(stolen.send().await.unwrap().status(), 404);

    let mut events = srv
        .http
        .get(url(&format!("{}/events", s.base)))
        .bearer_auth(&phone)
        .send()
        .await
        .unwrap();
    assert_eq!(events.status(), 200);
    let mut seen = String::new();
    until(&mut events, &mut seen, "event: ready").await;

    let (status, _) = s
        .ada
        .call(Method::DELETE, &format!("/devices/{lost}"), None)
        .await;
    assert_eq!(status, 200);
    let ended = tokio::time::timeout(Duration::from_secs(10), async {
        while events.chunk().await.unwrap().is_some() {}
    });
    ended.await.expect("the stream ends");
    let after = srv.http.get(url("/session")).bearer_auth(&phone);
    assert_eq!(after.send().await.unwrap().status(), 401);
    assert_eq!(s.ada.get("/devices").await.as_array().unwrap().len(), 1);
}

/// Ada's workspace with Alan in its first team only, and a second team he cannot see.
async fn two_teams<'a>(srv: &'a Srv) -> (Seeded<'a>, Browser<'a>, String) {
    let s = seeded(srv).await;
    let (_, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", s.workspace),
            Some(s.ada.token()),
            Some(json!({ "email": "alan@web.test", "role": 1, "team_id": s.team })),
        )
        .await;
    let alan = sign_in(srv, "alan@web.test").await;
    let (status, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(alan.token()),
            Some(json!({ "token": invited["token"] })),
        )
        .await;
    assert_eq!(status, 200, "{joined}");
    let design = json!({ "name": "Design", "key": "des" });
    let made = s
        .ada
        .send(Method::POST, &format!("{}/teams", s.base), design)
        .await;
    let other = text(&made["id"]);
    (s, alan, other)
}

/// The point of the log an answer to a read reflects.
async fn cursor(who: &Browser<'_>, base: &str) -> i64 {
    let r = who
        .request(Method::GET, &format!("{base}/directory"), None)
        .await;
    r.headers()["x-tracklet-cursor"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap()
}

fn ids(of: &J) -> Vec<String> {
    of.as_array()
        .map(|a| a.iter().map(text).collect())
        .unwrap_or_default()
}

/// The status, tag and body of a read by a client holding the answers tagged `held`.
async fn conditional(who: &Browser<'_>, path: &str, held: &str) -> (u16, String, Vec<u8>) {
    let r = who
        .srv
        .http
        .get(format!("{}/api/web{path}", who.srv.base))
        .header(header::COOKIE, &who.cookie)
        .header(header::IF_NONE_MATCH, held)
        .send()
        .await
        .unwrap();
    let status = r.status().as_u16();
    if status == 200 || status == 304 {
        assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store", "{path}");
        assert!(r.headers().contains_key("x-tracklet-cursor"), "{path}");
    }
    let tag = r.headers().get(header::ETAG);
    let tag = tag.map_or("", |t| t.to_str().unwrap()).to_string();
    (status, tag, r.bytes().await.unwrap().to_vec())
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unchanged_read_is_answered_not_modified(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, other) = two_teams(&srv).await;
    let issue = s.issue("Held", 0).await;
    let id = text(&issue["id"]);
    let labels = format!("{}/records/label", s.base);
    let reads = [
        format!("{}/directory", s.base),
        format!("{}/issues?team={}", s.base, s.team),
        format!("{}/issues/{id}", s.base),
        format!("{}/inbox", s.base),
        format!("{}/shell", s.base),
        labels.clone(),
    ];
    let mut held = vec![];
    for path in &reads {
        let (status, tag, body) = conditional(&alan, path, "").await;
        assert_eq!(status, 200, "{path}");
        assert!(tag.starts_with("W/\""), "{path}: {tag}");
        assert!(!body.is_empty());
        let again = conditional(&alan, path, &tag).await;
        assert_eq!((again.0, &again.1), (304, &tag), "{path}");
        assert!(again.2.is_empty(), "{path}");
        // Nobody else's answer, nor another question's.
        assert_eq!(conditional(&s.ada, path, &tag).await.0, 200, "{path}");
        held.push(tag);
    }
    let asked_otherwise = format!("{}&limit=1", reads[1]);
    assert_eq!(conditional(&alan, &asked_otherwise, &held[1]).await.0, 200);
    // One of several tags is enough.
    let several = held.join(", ");
    assert_eq!(conditional(&alan, &reads[3], &several).await.0, 304);

    // A new title changes what shows it and leaves the rest standing.
    let path = format!("{}/issues/{id}", s.base);
    s.ada
        .send(Method::PATCH, &path, json!({ "title": "Renamed" }))
        .await;
    let (status, tag, body) = conditional(&alan, &reads[2], &held[2]).await;
    assert_eq!(status, 200);
    assert_ne!(tag, held[2]);
    assert!(String::from_utf8_lossy(&body).contains("Renamed"));
    assert_eq!(conditional(&alan, &reads[1], &held[1]).await.0, 200);
    assert_eq!(conditional(&alan, &labels, &held[5]).await.0, 304);

    // What the rows do not hold says nothing of when it changes: no tag.
    let changes = format!("{}/changes?since=0", s.base);
    assert_eq!(conditional(&alan, &changes, "").await.1, "");
    // Nor do refusals.
    let missing = format!("{}/issues/ENG-999", s.base);
    let refused = conditional(&alan, &missing, "").await;
    assert_eq!((refused.0, refused.1.as_str()), (404, ""));

    // Access changes: the same question gets another tag, even where the rows read are the same.
    let me = alan.get("/session").await["account"]["id"].clone();
    let records = format!("{}/records", s.base);
    let join = json!({ "writes": [
        { "action": "insert", "model": "membership",
          "fields": { "user_id": me, "team_id": other, "role": 1 } },
    ] });
    s.ada.send(Method::POST, &records, join).await;
    let (status, tag, _) = conditional(&alan, &labels, &held[5]).await;
    assert_eq!(status, 200);
    assert_ne!(tag, held[5]);
    // Removed from the workspace, nothing stands.
    let his = s
        .ada
        .get(&format!(
            "{records}/membership?field=user_id&value={}",
            text(&me)
        ))
        .await;
    let leave: Vec<J> = his["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({ "action": "delete", "model": "membership", "id": m["id"] }))
        .collect();
    s.ada
        .send(Method::POST, &records, json!({ "writes": leave }))
        .await;
    assert_eq!(conditional(&alan, &labels, &tag).await.0, 403);
}

/// A client that takes Brotli or zstd is answered with it. (gzip, as before, is not asked for
/// here: this client undoes it and drops the header.)
#[sqlx::test(migrations = "../../migrations")]
async fn answers_are_compressed_as_the_client_accepts(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    for encoding in ["zstd", "br"] {
        let r = srv
            .http
            .get(format!("{}/api/web{}/directory", srv.base, s.base))
            .header(header::COOKIE, &s.ada.cookie)
            .header(header::ACCEPT_ENCODING, encoding)
            .send()
            .await
            .unwrap();
        let said = r.headers().get(header::CONTENT_ENCODING);
        assert_eq!(
            said.map(|e| e.as_bytes()),
            Some(encoding.as_bytes()),
            "{:?}",
            r.headers()
        );
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_copies_of_workspaces_stay_within_their_memory(pool: PgPool) {
    let roomy = serve(pool.clone()).await;
    let ada = seeded(&roomy).await;
    ada.ada.get(&format!("{}/directory", ada.base)).await;
    let (held, one) = roomy.state.web.cached();
    assert!(held == 1 && one > 1000, "{held} workspaces, {one} bytes");
    let mut workspaces = vec![ada.workspace.clone()];
    for n in 0..4 {
        let (status, made) = roomy
            .call(
                Method::POST,
                "/workspaces",
                Some(ada.ada.token()),
                Some(
                    json!({ "name": format!("More {n}"), "slug": format!("more-{n}"),
                             "team_name": "Team", "team_key": "TEA" }),
                ),
            )
            .await;
        assert_eq!(status, 200, "{made}");
        workspaces.push(text(&made["id"]));
    }

    // Room for two of them and a half.
    let limit = one * 5 / 2;
    let tight = support::replica(pool, |c| {
        c.dev_auth = true;
        c.read_cache_bytes = limit;
    })
    .await;
    let ada = sign_in(&tight, "ada@web.test").await;
    for round in 0..2 {
        for ws in &workspaces {
            let directory = ada.get(&format!("/workspaces/{ws}/directory")).await;
            assert_eq!(directory["teams"].as_array().unwrap().len(), 1);
            let (held, bytes) = tight.state.web.cached();
            assert!(bytes <= limit, "round {round}: {bytes} of {limit}");
            assert!((1..=2).contains(&held), "{held}");
        }
    }
    // What was dropped is loaded as it is now, and keeps up.
    let first = format!("/workspaces/{}", workspaces[0]);
    let label = json!({ "writes": [
        { "action": "insert", "model": "label", "fields": { "name": "Later", "color": "#fff" } },
    ] });
    ada.send(Method::POST, &format!("{first}/records"), label)
        .await;
    let labels = ada.get(&format!("{first}/records/label")).await;
    assert_eq!(labels["rows"][0]["name"], "Later");

    // A workspace larger than the limit alone is served and kept while it is the one read.
    let none = support::replica(tight.state.pg.clone(), |c| {
        c.dev_auth = true;
        c.read_cache_bytes = 0;
    })
    .await;
    let ada = sign_in(&none, "ada@web.test").await;
    for ws in &workspaces[..2] {
        ada.get(&format!("/workspaces/{ws}/directory")).await;
        assert_eq!(none.state.web.cached().0, 1);
    }

    // At start, those changed last are loaded.
    let started = support::replica(none.state.pg.clone(), |_| {}).await;
    server::web::warm(started.state.clone(), 3).await;
    assert_eq!(started.state.web.cached().0, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn changes_name_the_rows_and_never_one_the_reader_cannot_read(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, other) = two_teams(&srv).await;
    let issues = format!("{}/issues", s.base);
    let seen = s.issue("Shared", 0).await;
    let records = format!("{}/records", s.base);
    let view = json!({ "writes": [
        { "action": "insert", "model": "view",
          "fields": { "name": "Everyone's", "filter": "", "shared": true } },
    ] });
    let made = s.ada.send(Method::POST, &records, view).await;
    let gone = text(&made["ids"][0]);
    let from = cursor(&alan, &s.base).await;
    let mut events = alan
        .request(Method::GET, &format!("{}/events", s.base), None)
        .await;
    let mut stream = String::new();
    until(&mut events, &mut stream, "event: ready").await;

    // In a team Alan cannot see: an issue, a comment on it, and a relation to one he can.
    let hidden = s
        .ada
        .send(
            Method::POST,
            &issues,
            json!({ "team_id": other, "title": "Secret" }),
        )
        .await;
    let hidden_id = text(&hidden["id"]);
    let words = json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "psst" }] }] });
    let comments = format!("{issues}/{hidden_id}/comments");
    let commented = s.ada.send(Method::POST, &comments, words.clone()).await;
    let hidden_comment = text(&commented["comments"][0]["id"]);
    let relation = json!({ "kind": "related", "other": seen["id"] });
    s.ada
        .send(
            Method::POST,
            &format!("{issues}/{hidden_id}/relations"),
            relation,
        )
        .await;
    // A comment he may hear of.
    let said = format!("{issues}/{}/comments", text(&seen["id"]));
    let heard = s.ada.send(Method::POST, &said, words).await;
    let heard_comment = text(&heard["comments"][0]["id"]);
    // A view she stops sharing leaves his sight.
    let share = json!({ "writes": [
        { "action": "update", "model": "view", "id": gone, "fields": { "shared": false } },
    ] });
    s.ada.send(Method::POST, &records, share).await;

    let changes = alan.get(&format!("{}/changes?since={from}", s.base)).await;
    assert_eq!(changes["resync"], false, "{changes}");
    assert!(ids(&changes["changed"]["comment"]).contains(&heard_comment));
    assert!(
        ids(&changes["removed"]["view"]).contains(&gone),
        "{changes}"
    );
    assert!(
        ids(&changes["issues"]).contains(&text(&seen["id"])),
        "{changes}"
    );
    until(&mut events, &mut stream, &heard_comment).await;
    until(&mut events, &mut stream, &gone).await;
    for secret in [&hidden_id, &hidden_comment, &other] {
        assert!(!changes.to_string().contains(secret.as_str()), "{changes}");
        assert!(!stream.contains(secret.as_str()), "{stream}");
    }

    // Ada, who sees it all, still has the view: to her it changed.
    let hers = s.ada.get(&format!("{}/changes?since={from}", s.base)).await;
    assert!(ids(&hers["changed"]["view"]).contains(&gone), "{hers}");
    assert!(ids(&hers["changed"]["issue"]).contains(&hidden_id));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_stream_resumes_with_only_what_was_missed(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let before = s.issue("Before", 0).await;
    let events = format!("{}/events", s.base);
    let from = cursor(&s.ada, &s.base).await;

    let missed = s.issue("While away", 0).await;
    let mut resumed = s
        .ada
        .srv
        .http
        .get(format!("{}/api/web{events}", srv.base))
        .header(header::COOKIE, &s.ada.cookie)
        .header("last-event-id", from.to_string())
        .send()
        .await
        .unwrap();
    let mut seen = String::new();
    until(&mut resumed, &mut seen, "\"resumed\":true").await;
    let told = seen.find("event: change").expect("the change comes first");
    assert!(told < seen.find("event: ready").unwrap(), "{seen}");
    assert!(seen.contains(&text(&missed["id"])), "{seen}");
    assert!(!seen.contains(&text(&before["id"])), "{seen}");

    // Nothing missed: nothing but `ready`.
    let now = cursor(&s.ada, &s.base).await;
    let quiet = s.ada.get(&format!("{}/changes?since={now}", s.base)).await;
    assert_eq!(quiet["models"], json!([]));
    assert_eq!(quiet["cursor"], now);

    // A sub-issue shows on its parent's page.
    let part = json!({ "team_id": s.team, "title": "Part", "parent_id": before["id"] });
    s.ada
        .send(Method::POST, &format!("{}/issues", s.base), part)
        .await;
    let told = s.ada.get(&format!("{}/changes?since={now}", s.base)).await;
    assert!(
        ids(&told["issues"]).contains(&text(&before["id"])),
        "{told}"
    );
    // Taken out again, any page may have shown it.
    let child = ids(&told["changed"]["issue"]);
    let from = told["cursor"].as_i64().unwrap();
    let freed = json!({ "writes": [
        { "action": "update", "model": "issue", "id": child[0], "fields": { "parent_id": null } },
    ] });
    s.ada
        .send(Method::POST, &format!("{}/records", s.base), freed)
        .await;
    let told = s.ada.get(&format!("{}/changes?since={from}", s.base)).await;
    assert!(told.get("issues").is_none(), "{told}");

    // A write answers with the point it reached.
    let write = s
        .ada
        .request(
            Method::POST,
            &format!("{}/issues", s.base),
            Some(json!({ "team_id": s.team, "title": "Written" })),
        )
        .await;
    let reached: i64 = write.headers()["x-tracklet-cursor"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(reached > now);
}

#[sqlx::test(migrations = "../../migrations")]
async fn deletion_lost_access_and_a_compacted_log_are_told(pool: PgPool) {
    let srv = serve(pool.clone()).await;
    let (s, alan, _) = two_teams(&srv).await;
    let issue = s.issue("Doomed", 0).await;
    let id = text(&issue["id"]);
    let changes = |from: i64| format!("{}/changes?since={from}", s.base);

    let from = cursor(&alan, &s.base).await;
    let path = format!("{}/records", s.base);
    let delete = json!({ "writes": [{ "action": "delete", "model": "issue", "id": id }] });
    s.ada.send(Method::POST, &path, delete).await;
    let after = alan.get(&changes(from)).await;
    assert!(ids(&after["removed"]["issue"]).contains(&id), "{after}");

    // Taken out of the team: what he may read changed.
    let from = cursor(&alan, &s.base).await;
    let memberships = s
        .ada
        .get(&format!("{path}/membership?field=team_id&value={}", s.team))
        .await;
    let me = alan.get("/session").await["account"]["id"].clone();
    let his = memberships["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["user_id"] == me)
        .unwrap();
    let mut events = alan
        .request(Method::GET, &format!("{}/events", s.base), None)
        .await;
    let mut stream = String::new();
    until(&mut events, &mut stream, "event: ready").await;
    let leave =
        json!({ "writes": [{ "action": "delete", "model": "membership", "id": his["id"] }] });
    s.ada.send(Method::POST, &path, leave).await;
    assert_eq!(alan.get(&changes(from)).await["resync"], true);
    until(&mut events, &mut stream, "event: resync").await;

    // A point the log no longer reaches, or one it never had.
    let now = cursor(&s.ada, &s.base).await;
    assert_eq!(s.ada.get(&changes(now + 100)).await["resync"], true);
    assert_eq!(s.ada.get(&changes(now - 1)).await["resync"], false);
    sqlx::query("UPDATE workspace_sync_state SET min_retained_sync_id = $1")
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(s.ada.get(&changes(now - 1)).await["resync"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_read_holds_everything_written_before_it_on_either_process(pool: PgPool) {
    let one = serve(pool.clone()).await;
    let two = support::replica(pool, |c| c.dev_auth = true).await;
    let s = seeded(&one).await;
    let issue = text(&s.issue("0", 0).await["id"]);
    let path = format!("{}/issues/{issue}", s.base);
    let there = Browser {
        srv: &two,
        cookie: s.ada.cookie.clone(),
    };
    // The number in the title of the last write that was answered.
    let written = AtomicU32::new(0);
    const WRITES: u32 = 40;

    let write = async {
        for n in 1..=WRITES {
            let title = json!({ "title": n.to_string() });
            match n % 3 {
                0 => s.ada.send(Method::PATCH, &path, title).await,
                1 => there.send(Method::PATCH, &path, title).await,
                // The public API leaves both processes' copies behind.
                _ => {
                    let body = json!({ "workspace": s.workspace, "title": n.to_string() });
                    let (status, answer) = one
                        .call(
                            Method::PATCH,
                            &format!("/api/v1/issues/{issue}"),
                            Some(s.ada.token()),
                            Some(body),
                        )
                        .await;
                    assert_eq!(status, 200, "{answer}");
                    answer
                }
            };
            written.store(n, Ordering::SeqCst);
        }
    };
    let read = |who: usize| {
        let (browser, path, written) = (
            if who.is_multiple_of(2) {
                &s.ada
            } else {
                &there
            },
            &path,
            &written,
        );
        async move {
            let mut reads = 0;
            loop {
                let before = written.load(Ordering::SeqCst);
                let title = browser.get(path).await["issue"]["title"].clone();
                let seen: u32 = text(&title).parse().unwrap();
                assert!(
                    seen >= before,
                    "read {seen} after write {before} was answered"
                );
                reads += 1;
                if before == WRITES {
                    return reads;
                }
            }
        }
    };
    let (reads, ()) = tokio::join!(futures::future::join_all((0..12).map(read)), write);
    assert!(reads.iter().all(|n| *n > 1), "{reads:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_removed_member_and_an_ended_session_are_refused_at_once(pool: PgPool) {
    let one = serve(pool.clone()).await;
    let two = support::replica(pool, |c| c.dev_auth = true).await;
    let (s, alan, _) = two_teams(&one).await;
    let directory = format!("{}/directory", s.base);
    // The workspace is in the first process's memory, with Alan a member of it.
    alan.get(&directory).await;

    // Removed through the second process, which the first hears nothing from.
    let there = Browser {
        srv: &two,
        cookie: s.ada.cookie.clone(),
    };
    let me = text(&alan.get("/session").await["account"]["id"]);
    let records = format!("{}/records", s.base);
    let memberships = there
        .get(&format!("{records}/membership?field=user_id&value={me}"))
        .await;
    let writes: Vec<J> = memberships["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({ "action": "delete", "model": "membership", "id": m["id"] }))
        .collect();
    assert!(!writes.is_empty());
    there
        .send(Method::POST, &records, json!({ "writes": writes }))
        .await;
    let (status, body) = alan.call(Method::GET, &directory, None).await;
    assert_eq!(status, 403, "{body}");

    // A session ended through the second process.
    s.ada.get(&directory).await;
    let (status, _) = there.call(Method::POST, "/auth/sign-out", None).await;
    assert_eq!(status, 200);
    assert_eq!(s.ada.call(Method::GET, &directory, None).await.0, 401);
}

#[sqlx::test(migrations = "../../migrations")]
async fn changes_say_which_fields_of_an_issue_were_written(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let kept = text(&s.issue("Kept", 0).await["id"]);
    let gone = text(&s.issue("Gone", 0).await["id"]);
    let from = cursor(&s.ada, &s.base).await;
    let changes = format!("{}/changes?since={from}", s.base);
    let path = format!("{}/issues/{kept}", s.base);
    s.ada
        .send(Method::PATCH, &path, json!({ "title": "Renamed" }))
        .await;
    let told = s.ada.get(&changes).await;
    assert_eq!(told["fields"][&kept], json!(["title"]), "{told}");
    println!("{told}");

    // A second change adds its fields; an issue that was made or removed has none to name.
    s.ada
        .send(Method::PATCH, &path, json!({ "priority": 1 }))
        .await;
    let made = text(&s.issue("New", 0).await["id"]);
    let delete = json!({ "writes": [{ "action": "delete", "model": "issue", "id": gone }] });
    s.ada
        .send(Method::POST, &format!("{}/records", s.base), delete)
        .await;
    let told = s.ada.get(&changes).await;
    assert_eq!(
        told["fields"][&kept],
        json!(["priority", "title"]),
        "{told}"
    );
    assert!(told["fields"][&made].is_null(), "{told}");
    assert!(told["fields"][&gone].is_null(), "{told}");
}
