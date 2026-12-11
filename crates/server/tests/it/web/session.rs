//! Sign-in, sessions and devices: the cookie and its proof of origin, mailed links, installed apps and their tokens, removed members.
use super::*;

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
