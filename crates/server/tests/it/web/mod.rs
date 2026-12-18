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

/// The server's date, in days since 1970-01-01.
fn today() -> i64 {
    let since = std::time::UNIX_EPOCH.elapsed().expect("a clock after 1970");
    (since.as_secs() / 86_400) as i64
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

mod changes;
mod events;
mod import;
mod issues;
mod planning;
mod session;
