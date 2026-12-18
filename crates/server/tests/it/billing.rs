//! Who may start agent runs (real axum + Postgres, ADR 0028): with the mock provider only the
//! listed accounts, wherever they work, and a run stops before the model is asked once its
//! account is no longer listed.
use crate::support;

use reqwest::Method;
use serde_json::{Value as J, json};
use server::billing::{self, BillingConfig, NOT_ENTITLED};
use server::config::{Config, ModelConfig, TemporalConfig};
use sqlx::PgPool;
use support::{Srv, replica, text};
use uuid::Uuid;

/// A server that could run the agent: a key, and Temporal named (never reached here).
pub(crate) fn can_run(c: &mut Config, listed: &[&str]) {
    c.dev_auth = true;
    c.model = Some(ModelConfig {
        api_key: "test-key".into(),
        // Nothing listens: a request to the model would fail with other words.
        api_url: "http://127.0.0.1:9".into(),
        model: "claude-opus-5-5".into(),
    });
    c.temporal = Some(TemporalConfig {
        address: "127.0.0.1:9".into(),
        namespace: "test".into(),
        task_queue: "test".into(),
    });
    c.billing = BillingConfig::Mock {
        accounts: listed.iter().map(|a| a.to_string()).collect(),
    };
}

pub(crate) async fn ok(srv: &Srv, method: Method, path: &str, tok: &str, body: Option<J>) -> J {
    let (s, j) = srv.call(method, path, Some(tok), body).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

pub(crate) async fn sign_in(srv: &Srv, email: &str) -> String {
    let body = Some(json!({ "email": email }));
    let (s, j) = srv.call(Method::POST, "/auth/dev-login", None, body).await;
    assert_eq!(s, 200, "{j}");
    text(&j["session_token"])
}

pub(crate) async fn workspace(srv: &Srv, tok: &str, slug: &str) -> (String, String) {
    let body = json!({"name": slug, "slug": slug, "team_name": "Eng", "team_key": "ENG"});
    let made = ok(srv, Method::POST, "/workspaces", tok, Some(body)).await;
    (text(&made["id"]), text(&made["team_id"]))
}

async fn start(srv: &Srv, tok: &str, ws: &str) -> (u16, J) {
    let path = format!("/workspaces/{ws}/ai/runs");
    let body = Some(json!({ "prompt": "Say hello" }));
    srv.call(Method::POST, &path, Some(tok), body).await
}

/// What the two pages that offer runs say about them.
async fn said(srv: &Srv, tok: &str, ws: &str) -> (J, J) {
    let overview = ok(srv, Method::GET, &format!("/workspaces/{ws}/ai"), tok, None).await;
    let chats = format!("/workspaces/{ws}/ai/chats");
    let chats = ok(srv, Method::GET, &chats, tok, None).await;
    (
        overview["runs_unavailable"].clone(),
        chats["unavailable"].clone(),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_listed_accounts_start_runs(pool: PgPool) {
    // The owner is listed before they have ever signed in.
    let srv = replica(pool.clone(), |c| can_run(c, &["owner@example.test"])).await;
    let owner = sign_in(&srv, "Owner@example.test").await;
    let (mine, team) = workspace(&srv, &owner, "mine").await;
    assert_eq!(said(&srv, &owner, &mine).await, (J::Null, J::Null));
    let (s, j) = start(&srv, &owner, &mine).await;
    assert_eq!(s, 200, "{j}");

    // Someone who signs up and makes their own workspace cannot spend.
    let other = sign_in(&srv, "other@example.test").await;
    let (theirs, _) = workspace(&srv, &other, "theirs").await;
    assert_eq!(
        said(&srv, &other, &theirs).await,
        (json!(NOT_ENTITLED), json!(NOT_ENTITLED))
    );
    let (s, j) = start(&srv, &other, &theirs).await;
    assert_eq!((s, j["error"].as_str()), (403, Some(NOT_ENTITLED)), "{j}");

    // Nor can an admin invited to the paying account's workspace.
    let invite = json!({"email": "mate@example.test", "role": 2, "team_id": team});
    let path = format!("/workspaces/{mine}/invitations");
    let invited = ok(&srv, Method::POST, &path, &owner, Some(invite)).await;
    let mate = sign_in(&srv, "mate@example.test").await;
    let accept = Some(json!({"token": invited["token"]}));
    ok(&srv, Method::POST, "/invitations/accept", &mate, accept).await;
    assert_eq!(start(&srv, &mate, &mine).await.0, 403);

    let runs: i64 = sqlx::query_scalar("SELECT count(*) FROM ai_runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(runs, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_taken_off_the_list_stops_spending(pool: PgPool) {
    let before = replica(pool.clone(), |c| can_run(c, &["owner@example.test"])).await;
    let owner = sign_in(&before, "owner@example.test").await;
    let (ws, _) = workspace(&before, &owner, "mine").await;
    let (s, j) = start(&before, &owner, &ws).await;
    assert_eq!(s, 200, "{j}");
    let run: Uuid = text(&j["id"]).parse().unwrap();

    // The server starts again with another list, which already has an account.
    let after = replica(pool.clone(), |c| can_run(c, &["next@example.test"])).await;
    let next = sign_in(&before, "next@example.test").await;
    billing::reconcile(&after.state).await.unwrap();
    assert_eq!(start(&after, &owner, &ws).await.0, 403);
    let (theirs, _) = workspace(&after, &next, "theirs").await;
    assert_eq!(start(&after, &next, &theirs).await.0, 200);

    // The waiting run ends without a request to the model.
    server::ai::runs::model_turn(&after.state, run)
        .await
        .unwrap();
    let (status, problem): (String, Option<String>) =
        sqlx::query_as("SELECT status, problem FROM ai_runs WHERE id = $1")
            .bind(run)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (status.as_str(), problem.as_deref()),
        ("failed", Some(NOT_ENTITLED))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn with_billing_off_every_member_starts_runs(pool: PgPool) {
    let srv = replica(pool, |c| {
        can_run(c, &[]);
        c.billing = BillingConfig::Off;
    })
    .await;
    let anyone = sign_in(&srv, "anyone@example.test").await;
    let (ws, _) = workspace(&srv, &anyone, "any").await;
    assert_eq!(start(&srv, &anyone, &ws).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_stopped_during_a_model_call_stays_stopped(pool: PgPool) {
    // A model that answers with a tool call, after the run was stopped.
    let stopped = pool.clone();
    let answer = move || {
        let pool = stopped.clone();
        async move {
            sqlx::query("UPDATE ai_runs SET status = 'cancelled', finished_at = now()")
                .execute(&pool)
                .await
                .unwrap();
            axum::Json(json!({
                "model": "claude-opus-5-5",
                "stop_reason": "tool_use",
                "content": [{ "type": "tool_use", "id": "t1", "name": "get_issue", "input": {} }],
                "usage": { "input_tokens": 100, "output_tokens": 20 },
            }))
        }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().route("/v1/messages", axum::routing::post(answer));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let srv = replica(pool.clone(), |c| {
        can_run(c, &["owner@example.test"]);
        c.model.as_mut().unwrap().api_url = url.clone();
    })
    .await;
    let owner = sign_in(&srv, "owner@example.test").await;
    let (ws, _) = workspace(&srv, &owner, "mine").await;
    let (s, j) = start(&srv, &owner, &ws).await;
    assert_eq!(s, 200, "{j}");
    let run: Uuid = text(&j["id"]).parse().unwrap();
    server::ai::runs::model_turn(&srv.state, run).await.unwrap();

    let (status, turns, calls): (String, i32, i64) = sqlx::query_as(
        "SELECT status, turns, (SELECT count(*) FROM ai_tool_calls WHERE run_id = r.id)
         FROM ai_runs r WHERE id = $1",
    )
    .bind(run)
    .fetch_one(&pool)
    .await
    .unwrap();
    // The turn is counted (and so paid for), and nothing it asked for is kept to be run.
    assert_eq!((status.as_str(), turns, calls), ("cancelled", 1, 0));
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_has_only_a_few_runs_going(pool: PgPool) {
    let srv = replica(pool.clone(), |c| can_run(c, &["owner@example.test"])).await;
    let owner = sign_in(&srv, "owner@example.test").await;
    let (ws, _) = workspace(&srv, &owner, "mine").await;
    for _ in 0..3 {
        let (s, j) = start(&srv, &owner, &ws).await;
        assert_eq!(s, 200, "{j}");
    }
    let (s, j) = start(&srv, &owner, &ws).await;
    assert_eq!(s, 409, "{j}");
    sqlx::query("UPDATE ai_runs SET status = 'done', finished_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(start(&srv, &owner, &ws).await.0, 200);
}
