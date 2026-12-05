//! Error reports of the browser app: the page learns where to report, and its reports pass
//! through this server to that one project only, from the app's own page, within a limit per
//! address, without a session.
use crate::support;

use axum::{
    Router,
    body::Bytes,
    extract::{RawQuery, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use parking_lot::Mutex;
use reqwest::Method;
use server::config::WebDsn;
use sqlx::PgPool;
use std::sync::Arc;
use support::{Srv, server};

/// What the stand-in for Sentry received, and what it answers.
#[derive(Clone, Default)]
struct Sentry {
    got: Arc<Mutex<Vec<(String, String, Bytes)>>>,
    full: Arc<Mutex<bool>>,
}

async fn envelope(
    State(s): State<Sentry>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, HeaderMap) {
    let forwarded = headers
        .get("x-forwarded-for")
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    s.got
        .lock()
        .push((query.unwrap_or_default(), forwarded, body));
    let mut out = HeaderMap::new();
    if *s.full.lock() {
        out.insert(
            "x-sentry-rate-limits",
            "60:error:organization".parse().unwrap(),
        );
        out.insert("retry-after", "60".parse().unwrap());
        return (StatusCode::TOO_MANY_REQUESTS, out);
    }
    (StatusCode::OK, out)
}

/// A stand-in Sentry, and a DSN of its project 42.
async fn stand_in() -> (Sentry, String) {
    let sentry = Sentry::default();
    let app = Router::new()
        .route("/api/42/envelope/", post(envelope))
        .with_state(sentry.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (sentry, format!("http://publickey@{addr}/42"))
}

fn report(dsn: &str) -> String {
    format!(
        "{{\"event_id\":\"a1\",\"dsn\":\"{dsn}\"}}\n{{\"type\":\"event\"}}\n{{\"message\":\"x\"}}\n"
    )
}

async fn send(srv: &Srv, body: String, from_app: bool) -> reqwest::Response {
    let mut r = srv
        .http
        .post(format!("{}/api/web/errors", srv.base))
        .header("content-type", "text/plain;charset=UTF-8")
        .body(body);
    if from_app {
        r = r.header("x-tracklet-web", "1");
    }
    r.send().await.unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_a_dsn_the_page_reports_nothing(pool: PgPool) {
    let (srv, _) = server(pool, |_| {}).await;
    let (s, said) = srv
        .call(Method::GET, "/api/web/error-reporting", None, None)
        .await;
    assert_eq!(s, 200);
    assert!(said["dsn"].is_null(), "{said}");
    assert_eq!(said["environment"], "production");
    let r = send(&srv, report("http://k@127.0.0.1:1/42"), true).await;
    assert_eq!(r.status(), 404);
}

#[sqlx::test(migrations = "../../migrations")]
async fn reports_pass_to_the_project_only(pool: PgPool) {
    let (sentry, dsn) = stand_in().await;
    let parsed = WebDsn::parse(&dsn).unwrap();
    let (srv, _) = server(pool, |c| {
        c.web_dsn = Some(parsed);
        c.sentry_environment = "beta".into();
    })
    .await;

    // The page learns where to report, without a session.
    let (s, said) = srv
        .call(Method::GET, "/api/web/error-reporting", None, None)
        .await;
    assert_eq!(s, 200);
    assert_eq!(said["dsn"], dsn.as_str());
    assert_eq!(said["environment"], "beta");

    // A report of the app's page, without a session (the sign-in page), is passed on as it is,
    // with nothing of the visitor's.
    let r = send(&srv, report(&dsn), true).await;
    assert_eq!(r.status(), 200);
    {
        let got = sentry.got.lock();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "sentry_key=publickey&sentry_version=7");
        assert_eq!(got[0].1, "", "no client address is passed on");
        assert_eq!(got[0].2, Bytes::from(report(&dsn)));
    }

    // Not from the app's page, or for another project, or too large: refused, nothing sent.
    assert_eq!(send(&srv, report(&dsn), false).await.status(), 403);
    let other = dsn.replace("/42", "/43");
    assert_eq!(send(&srv, report(&other), true).await.status(), 400);
    let elsewhere = "http://publickey@evil.example/42";
    assert_eq!(send(&srv, report(elsewhere), true).await.status(), 400);
    assert_eq!(
        send(&srv, "not an envelope".into(), true).await.status(),
        400
    );
    let large = format!("{}{}", report(&dsn), "x".repeat(200 * 1024));
    assert_eq!(send(&srv, large, true).await.status(), 413);
    assert_eq!(sentry.got.lock().len(), 1);

    // Sentry's own limits reach the page, so that it waits.
    *sentry.full.lock() = true;
    let r = send(&srv, report(&dsn), true).await;
    assert_eq!(r.status(), 429);
    assert_eq!(r.headers()["x-sentry-rate-limits"], "60:error:organization");
    assert_eq!(r.headers()["retry-after"], "60");
}

#[sqlx::test(migrations = "../../migrations")]
async fn one_address_sends_at_most_sixty_an_hour(pool: PgPool) {
    let (sentry, dsn) = stand_in().await;
    let parsed = WebDsn::parse(&dsn).unwrap();
    let (srv, _) = server(pool, |c| c.web_dsn = Some(parsed)).await;
    for _ in 0..60 {
        assert_eq!(send(&srv, report(&dsn), true).await.status(), 200);
    }
    assert_eq!(send(&srv, report(&dsn), true).await.status(), 429);
    assert_eq!(sentry.got.lock().len(), 60);
}
