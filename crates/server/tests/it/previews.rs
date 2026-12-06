//! Link previews (TRK-183) end to end: a stand-in provider answers as oEmbed providers do, and the
//! server keeps only what it should, once per workspace, for members only.
use crate::support::{self, Srv};

use axum::{
    Router,
    extract::{Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A provider on this machine; counts what it is asked.
struct Provider {
    base: String,
    asked: Arc<AtomicUsize>,
}

async fn provider() -> Provider {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(AtomicUsize::new(0));
    let app = Router::new()
        .route("/oembed", get(oembed))
        .route(
            "/thumb.png",
            get(|| async { ([(header::CONTENT_TYPE, "image/png")], b"PNG!".to_vec()) }),
        )
        .route(
            "/thumb.svg",
            get(|| async { ([(header::CONTENT_TYPE, "image/svg+xml")], "<svg/>") }),
        )
        .with_state((base.clone(), asked.clone()));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Provider { base, asked }
}

/// Answers by the `v` of the YouTube link it is asked about.
async fn oembed(
    State((base, asked)): State<(String, Arc<AtomicUsize>)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    asked.fetch_add(1, Ordering::SeqCst);
    assert_eq!(q.get("format").map(String::as_str), Some("json"));
    let link = url::Url::parse(&q["url"]).unwrap();
    let v = link
        .query_pairs()
        .find(|(k, _)| k == "v")
        .map(|(_, v)| v.to_string())
        .unwrap_or_default();
    let thumb = format!("{base}/thumb.png");
    match v.as_str() {
        "ok" => axum::Json(json!({
            "title": "A talk\u{7}", "author_name": "Ada", "thumbnail_url": thumb,
            "html": "<iframe src=\"https://evil.test\"></iframe>", "type": "video",
        }))
        .into_response(),
        "foreign" => axum::Json(json!({
            "title": "Elsewhere", "thumbnail_url": "https://evil.test/x.png",
        }))
        .into_response(),
        "svg" => {
            axum::Json(json!({ "title": "Drawn", "thumbnail_url": format!("{base}/thumb.svg") }))
                .into_response()
        }
        "big" => axum::Json(json!({ "title": "x".repeat(70 * 1024) })).into_response(),
        "text" => ([(header::CONTENT_TYPE, "text/html")], "<html>").into_response(),
        "redirect" => (
            StatusCode::FOUND,
            [(header::LOCATION, format!("{base}/oembed?v=ok"))],
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn serve(pool: PgPool, p: &Provider, on: bool) -> Srv {
    let endpoint = format!("{}/oembed", p.base);
    support::server(pool, |c| {
        c.dev_auth = true;
        c.link_previews = on;
        c.link_preview_endpoint = Some(endpoint);
    })
    .await
    .0
}

/// A browser's session cookie for `email`.
async fn cookie(srv: &Srv, email: &str) -> String {
    let r = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let set = r.headers()[header::SET_COOKIE].to_str().unwrap();
    set.split(';').next().unwrap().to_string()
}

/// A workspace made by `cookie`'s person.
async fn workspace(srv: &Srv, cookie: &str, slug: &str) -> String {
    let token = cookie.split_once('=').unwrap().1;
    let (status, made) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(token),
            Some(json!({ "name": slug, "slug": slug, "team_name": "Engineering", "team_key": "ENG" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    made["id"].as_str().unwrap().to_string()
}

async fn fetch(srv: &Srv, cookie: &str, path: &str) -> reqwest::Response {
    srv.http
        .get(format!("{}/api/web{path}", srv.base))
        .header(header::COOKIE, cookie)
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap()
}

/// The preview answer for `link` in `ws`.
async fn preview(srv: &Srv, cookie: &str, ws: &str, link: &str) -> J {
    let q = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("url", link)
        .finish();
    let r = fetch(srv, cookie, &format!("/workspaces/{ws}/link-preview?{q}")).await;
    assert_eq!(r.status(), 200);
    r.json::<J>().await.unwrap()["preview"].clone()
}

fn yt(v: &str) -> String {
    format!("https://www.youtube.com/watch?v={v}")
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_preview_is_asked_once_and_keeps_only_plain_text(pool: PgPool) {
    let p = provider().await;
    let srv = serve(pool, &p, true).await;
    let ada = cookie(&srv, "ada@previews.test").await;
    let ws = workspace(&srv, &ada, "previews").await;

    let first = preview(&srv, &ada, &ws, &yt("ok")).await;
    assert_eq!(first["provider"], "youtube");
    assert_eq!(first["provider_name"], "YouTube");
    assert_eq!(first["kind"], "video");
    assert_eq!(first["title"], "A talk");
    assert_eq!(first["author"], "Ada");
    assert_eq!(first["has_thumbnail"], true);
    assert!(first.get("html").is_none(), "{first}");
    let again = preview(&srv, &ada, &ws, "http://www.youtube.com/watch?v=ok#t=3").await;
    assert_eq!(again["id"], first["id"]);
    assert_eq!(p.asked.load(Ordering::SeqCst), 1, "kept, not asked again");

    let image = fetch(
        &srv,
        &ada,
        &format!(
            "/workspaces/{ws}/link-previews/{}/thumbnail",
            first["id"].as_str().unwrap()
        ),
    )
    .await;
    assert_eq!(image.status(), 200);
    assert_eq!(image.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(image.headers()[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(image.bytes().await.unwrap().as_ref(), b"PNG!");

    for other in [
        "https://example.com/watch?v=ok",
        "https://docs.google.com/document/d/abc/edit",
        "https://www.youtube.com.evil.test/watch?v=ok",
        "http://127.0.0.1/watch?v=ok",
    ] {
        assert_eq!(preview(&srv, &ada, &ws, other).await, J::Null, "{other}");
    }
    assert_eq!(
        p.asked.load(Ordering::SeqCst),
        1,
        "links off the list are never asked about"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_a_provider_should_not_give_is_refused(pool: PgPool) {
    let p = provider().await;
    let srv = serve(pool, &p, true).await;
    let ada = cookie(&srv, "ada@previews.test").await;
    let ws = workspace(&srv, &ada, "previews").await;

    let foreign = preview(&srv, &ada, &ws, &yt("foreign")).await;
    assert_eq!(foreign["title"], "Elsewhere");
    assert_eq!(
        foreign["has_thumbnail"], false,
        "a thumbnail on another host is dropped"
    );
    for v in ["big", "text", "redirect", "missing"] {
        assert_eq!(preview(&srv, &ada, &ws, &yt(v)).await, J::Null, "{v}");
    }
    let asked = p.asked.load(Ordering::SeqCst);
    assert_eq!(preview(&srv, &ada, &ws, &yt("missing")).await, J::Null);
    assert_eq!(
        p.asked.load(Ordering::SeqCst),
        asked,
        "a missing preview is kept too"
    );

    let drawn = preview(&srv, &ada, &ws, &yt("svg")).await;
    let image = fetch(
        &srv,
        &ada,
        &format!(
            "/workspaces/{ws}/link-previews/{}/thumbnail",
            drawn["id"].as_str().unwrap()
        ),
    )
    .await;
    assert_eq!(image.status(), 502, "SVG is not passed on");
}

#[sqlx::test(migrations = "../../migrations")]
async fn previews_stay_in_their_workspace(pool: PgPool) {
    let p = provider().await;
    let srv = serve(pool, &p, true).await;
    let ada = cookie(&srv, "ada@previews.test").await;
    let ws = workspace(&srv, &ada, "previews").await;
    let seen = preview(&srv, &ada, &ws, &yt("ok")).await;
    let id = seen["id"].as_str().unwrap();

    let eve = cookie(&srv, "eve@else.test").await;
    let hers = workspace(&srv, &eve, "else").await;
    let r = fetch(&srv, &eve, &format!("/workspaces/{ws}/link-preview?url=x")).await;
    assert_eq!(r.status(), 403, "not a member");
    let r = fetch(
        &srv,
        &eve,
        &format!("/workspaces/{ws}/link-previews/{id}/thumbnail"),
    )
    .await;
    assert_eq!(r.status(), 403, "not a member");
    let r = fetch(
        &srv,
        &eve,
        &format!("/workspaces/{hers}/link-previews/{id}/thumbnail"),
    )
    .await;
    assert_eq!(r.status(), 404, "another workspace's preview");

    let own = preview(&srv, &eve, &hers, &yt("ok")).await;
    assert_ne!(own["id"], seen["id"]);
    assert_eq!(
        p.asked.load(Ordering::SeqCst),
        2,
        "each workspace asks for itself"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn previews_can_be_turned_off(pool: PgPool) {
    let p = provider().await;
    let srv = serve(pool, &p, false).await;
    let ada = cookie(&srv, "ada@previews.test").await;
    let ws = workspace(&srv, &ada, "previews").await;
    assert_eq!(preview(&srv, &ada, &ws, &yt("ok")).await, J::Null);
    assert_eq!(p.asked.load(Ordering::SeqCst), 0);
}

/// The desktop's routes (`/api/link-preview`), for the bearer session it holds: the same answers
/// as the web API's, to members only.
#[sqlx::test(migrations = "../../migrations")]
async fn the_desktop_asks_with_its_session(pool: PgPool) {
    let p = provider().await;
    let srv = serve(pool, &p, true).await;
    let ada = cookie(&srv, "ada@previews.test").await;
    let ws = workspace(&srv, &ada, "previews").await;
    let token = ada.split_once('=').unwrap().1.to_string();
    let ask = |bearer: Option<String>, path: String| {
        let mut req = srv.http.get(format!("{}{path}", srv.base));
        if let Some(t) = bearer {
            req = req.bearer_auth(t);
        }
        req.send()
    };
    let q = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("workspace", &ws)
        .append_pair("url", &yt("ok"))
        .finish();
    let preview_path = format!("/api/link-preview?{q}");

    let r = ask(None, preview_path.clone()).await.unwrap();
    assert_eq!(r.status(), 401, "no token");

    let r = ask(Some(token.clone()), preview_path.clone())
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let seen = r.json::<J>().await.unwrap()["preview"].clone();
    assert_eq!(seen["provider_name"], "YouTube");
    assert_eq!(seen["title"], "A talk");
    assert_eq!(seen["has_thumbnail"], true);
    let id = seen["id"].as_str().unwrap().to_string();
    assert_eq!(
        preview(&srv, &ada, &ws, &yt("ok")).await["id"],
        seen["id"],
        "the same preview as the web's"
    );
    let thumb_path = format!("/api/link-previews/{id}/thumbnail?workspace={ws}");
    let image = ask(Some(token.clone()), thumb_path.clone()).await.unwrap();
    assert_eq!(image.status(), 200);
    assert_eq!(image.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(image.headers()[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(
        image.headers()[header::CONTENT_SECURITY_POLICY],
        "default-src 'none'"
    );
    assert_eq!(image.bytes().await.unwrap().as_ref(), b"PNG!");

    let r = ask(Some(token.clone()), "/api/link-preview?url=x".into())
        .await
        .unwrap();
    assert_eq!(r.status(), 400, "which workspace");

    let eve = cookie(&srv, "eve@else.test").await;
    let eve = eve.split_once('=').unwrap().1.to_string();
    let r = ask(Some(eve.clone()), preview_path).await.unwrap();
    assert_eq!(r.status(), 403, "not a member");
    let r = ask(Some(eve), thumb_path).await.unwrap();
    assert_eq!(r.status(), 403, "not a member");

    // A key pinned to one workspace asks nothing of another, even one its owner is in.
    let other = workspace(&srv, &ada, "elsewhere").await;
    let (s, made) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{ws}/tokens"),
            Some(&token),
            Some(json!({ "name": "key", "scopes": "read" })),
        )
        .await;
    assert_eq!(s, 200, "{made}");
    let key = made["token"].as_str().unwrap().to_string();
    let elsewhere = format!("/api/link-preview?workspace={other}&url=x");
    let r = ask(Some(key.clone()), elsewhere).await.unwrap();
    assert_eq!(r.status(), 403, "pinned to another workspace");
    let r = ask(
        Some(key),
        format!("/api/link-previews/{id}/thumbnail?workspace={other}"),
    )
    .await
    .unwrap();
    assert_eq!(r.status(), 403, "pinned to another workspace");
    assert_eq!(p.asked.load(Ordering::SeqCst), 1, "asked once in all");
}
