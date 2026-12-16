//! How many database statements each web read may run (`perf/web-budgets.json`).
//!
//! The server counts them as it does in production (`server::measure`); this file reads them back
//! from the metrics after one request of each kind on a workspace already in memory. A read that
//! needs more fails here: lower the number when a change saves a statement, raise it only with the
//! reason in the commit.
use crate::support;

use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use reqwest::header;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{Srv, text};
use tracing_subscriber::layer::SubscriberExt;

const BUDGETS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../perf/web-budgets.json"
));

/// Statements run so far by `GET route`.
fn statements(metrics: &PrometheusHandle, route: &str) -> f64 {
    statements_of(metrics, "GET", route)
}

fn statements_of(metrics: &PrometheusHandle, method: &str, route: &str) -> f64 {
    metrics
        .render()
        .lines()
        .filter(|l| {
            l.starts_with("tracklet_http_db_queries_sum{")
                && l.contains(&format!("method=\"{method}\""))
                && l.contains(&format!("route=\"{route}\""))
        })
        .filter_map(|l| l.rsplit(' ').next()?.parse::<f64>().ok())
        .sum()
}

async fn get(srv: &Srv, cookie: &str, path: &str) -> J {
    let answer = srv
        .http
        .get(format!("{}/api/web{path}", srv.base))
        .header(header::COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status(), 200, "{path}");
    answer.json().await.unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn each_read_stays_within_its_statement_budget(pool: PgPool) {
    let metrics = PrometheusBuilder::new().install_recorder().unwrap();
    // Statements are counted from the records sqlx writes.
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry().with(server::measure::query_counter()),
    )
    .unwrap();
    let srv = support::server(pool, |c| c.dev_auth = true).await.0;

    let signed_in = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": "ada@budget.test" }))
        .send()
        .await
        .unwrap();
    let cookie = signed_in.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let token = cookie.split_once('=').unwrap().1;
    let (status, made) = srv
        .call(
            reqwest::Method::POST,
            "/workspaces",
            Some(token),
            Some(json!({ "name": "Budget", "slug": "budget", "team_name": "Engineering", "team_key": "ENG" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    let ws = text(&made["id"]);
    let team = text(&made["team_id"]);
    let me =
        text(&get(&srv, &cookie, &format!("/workspaces/{ws}/directory")).await["me"]["user_id"]);
    let issue: J = srv
        .http
        .post(format!("{}/api/web/workspaces/{ws}/issues", srv.base))
        .header(header::COOKIE, &cookie)
        .header("x-tracklet-web", "1")
        .json(&json!({ "team_id": team, "title": "Counted", "assignee_id": me }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let issue = text(&issue["id"]);

    let budgets: J = serde_json::from_str(BUDGETS).unwrap();
    let allowed = budgets["statements"].as_object().unwrap();
    assert!(!allowed.is_empty());
    let mut over = Vec::new();
    for (route, budget) in allowed {
        let path = route
            .strip_prefix("/api/web")
            .unwrap()
            .replace("{ws}", &ws)
            .replace("{issue}", &issue)
            .replace("{team}", &team)
            .replace("{model}", "view");
        let path = match route.as_str() {
            r if r.ends_with("/changes") => format!("{path}?since=0"),
            r if r.ends_with("/cycles") => format!("{path}?team={team}"),
            r if r.ends_with("/records") => format!("{path}?of=view,label"),
            _ => path,
        };
        // The first request of a session also writes down that the token was used.
        get(&srv, &cookie, &path).await;
        // The counters are the process's: tests running beside this one add to them, never take
        // away, so the lowest of a few reads is this read's own.
        let mut ran = f64::INFINITY;
        for _ in 0..5 {
            let before = statements(&metrics, route);
            get(&srv, &cookie, &path).await;
            ran = ran.min(statements(&metrics, route) - before);
            if ran <= budget.as_f64().unwrap() {
                break;
            }
        }
        assert!(ran > 0.0, "{route}: nothing counted");
        println!("{route}: {ran}");
        if ran > budget.as_f64().unwrap() {
            over.push(format!("{route}: {ran} statements, {budget} allowed"));
        }
    }
    assert!(over.is_empty(), "over budget:\n{}", over.join("\n"));

    // A heartbeat of someone on an issue asks the database for the token alone.
    let presence = "/api/web/workspaces/{ws}/presence";
    let announced = || {
        srv.http
            .post(format!("{}/api/web/workspaces/{ws}/presence", srv.base))
            .header(header::COOKIE, &cookie)
            .header("x-tracklet-web", "1")
            .json(&json!({ "issue_id": issue }))
            .send()
    };
    assert_eq!(announced().await.unwrap().status(), 204);
    let before = statements_of(&metrics, "POST", presence);
    assert_eq!(announced().await.unwrap().status(), 204);
    let ran = statements_of(&metrics, "POST", presence) - before;
    let allowed = budgets["statements_per_heartbeat"].as_f64().unwrap();
    assert!(
        ran <= allowed,
        "presence: {ran} statements, {allowed} allowed"
    );

    // Catching up costs the same however much changed, deleted rows included. The changes are
    // made through a second process, so this one's copy is behind.
    let there = support::replica(srv.state.pg.clone(), |c| c.dev_auth = true).await;
    let write = async |path: String, body: J| -> J {
        let answer = there
            .http
            .post(format!("{}/api/web/workspaces/{ws}{path}", there.base))
            .header(header::COOKIE, &cookie)
            .header("x-tracklet-web", "1")
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(answer.status(), 200, "{path}");
        answer.json().await.unwrap()
    };
    let route = "/api/web/workspaces/{ws}/issues";
    let list = format!("/workspaces/{ws}/issues");
    let allowed = budgets["statements_after_a_change"][route]
        .as_f64()
        .unwrap();
    let mut ids = Vec::new();
    for changes in [1, 12] {
        let mut made = Vec::new();
        for n in 0..changes {
            let body = json!({ "team_id": team, "title": format!("Later {n}") });
            made.push(text(&write("/issues".into(), body).await["id"]));
        }
        let deletes: Vec<J> = ids
            .iter()
            .map(|id| json!({ "action": "delete", "model": "issue", "id": id }))
            .collect();
        if !deletes.is_empty() {
            write("/records".into(), json!({ "writes": deletes })).await;
        }
        let before = statements(&metrics, route);
        let page = get(&srv, &cookie, &list).await;
        let ran = statements(&metrics, route) - before;
        assert!(
            ran <= allowed,
            "{changes} changes: {ran} statements, {allowed} allowed"
        );
        let listed: Vec<String> = page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| text(&i["id"]))
            .collect();
        assert!(made.iter().all(|id| listed.contains(id)), "{page}");
        assert!(ids.iter().all(|id| !listed.contains(id)), "{page}");
        ids = made;
    }
}
