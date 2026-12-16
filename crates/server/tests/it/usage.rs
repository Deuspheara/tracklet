//! What the rail reads: mails and agent actions this month, and the approvals that wait.
use crate::support;

use reqwest::header;
use serde_json::{Value as J, json};
use server::mail_count::{Kind, record};
use sqlx::PgPool;
use support::{Srv, text};
use uuid::Uuid;

async fn sign_in(srv: &Srv, email: &str) -> (String, String) {
    let r = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email }))
        .send()
        .await
        .unwrap();
    let cookie = r.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let token = cookie.split_once('=').unwrap().1.to_string();
    (cookie, token)
}

async fn usage(srv: &Srv, cookie: &str, ws: &str) -> (u16, J) {
    let r = srv
        .http
        .get(format!("{}/api/web/workspaces/{ws}/usage", srv.base))
        .header(header::COOKIE, cookie)
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(J::Null))
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_month_is_counted_for_this_workspace_only(pool: PgPool) {
    let (srv, _) = support::server(pool.clone(), |c| c.dev_auth = true).await;
    let (cookie, token) = sign_in(&srv, "ada@usage.test").await;
    let body = json!({ "name": "Use", "slug": "use", "team_name": "Eng", "team_key": "ENG" });
    let (s, made) = srv
        .call(
            reqwest::Method::POST,
            "/workspaces",
            Some(&token),
            Some(body),
        )
        .await;
    assert_eq!(s, 200, "{made}");
    let ws = text(&made["id"]);
    let id: Uuid = ws.parse().unwrap();

    let (s, fresh) = usage(&srv, &cookie, &ws).await;
    assert_eq!(s, 200, "{fresh}");
    assert_eq!(fresh["mails"], json!({ "used": 0, "limit": null }));
    assert_eq!(fresh["agent_actions"], json!({ "used": 0, "limit": null }));
    assert_eq!(fresh["approvals_pending"], 0);
    assert_eq!(fresh["period"].as_str().unwrap().len(), 7);

    record(&pool, Some(id), Kind::Notification).await;
    record(&pool, Some(id), Kind::Invitation).await;
    record(&pool, Some(Uuid::now_v7()), Kind::Notification).await;
    // Last month does not count.
    sqlx::query("INSERT INTO mail_counts (workspace_id, kind, day, sent) VALUES ($1, 'x', (now() - interval '40 days')::date, 9)")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    // One change done and one refused; one approval waiting.
    for (status, call) in [("done", Uuid::now_v7()), ("refused", Uuid::now_v7())] {
        sqlx::query(
            "INSERT INTO ai_tool_calls (id, workspace_id, on_behalf_of, may_read, may_write, tool, input, input_hash, status)
             VALUES ($1, $2, $2, true, true, 't', '{}', 'h', $3)",
        )
        .bind(call)
        .bind(id)
        .bind(status)
        .execute(&pool)
        .await
        .unwrap();
    }
    let waiting = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ai_tool_calls (id, workspace_id, on_behalf_of, may_read, may_write, tool, input, input_hash, status)
         VALUES ($1, $2, $2, true, true, 't', '{}', 'h2', 'waiting')",
    )
    .bind(waiting)
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ai_approvals (id, call_id, workspace_id, requested_for, why, preview, expires_at)
         VALUES ($1, $2, $3, $3, 'w', '{}', now() + interval '1 day')",
    )
    .bind(Uuid::now_v7())
    .bind(waiting)
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();

    let (_, now) = usage(&srv, &cookie, &ws).await;
    assert_eq!(now["mails"]["used"], 2, "{now}");
    assert_eq!(now["agent_actions"]["used"], 1, "{now}");
    // The owner is an admin: every waiting approval is theirs to see.
    assert_eq!(now["approvals_pending"], 1, "{now}");

    // Someone outside the workspace reads nothing.
    let (other, _) = sign_in(&srv, "eve@usage.test").await;
    let (s, _) = usage(&srv, &other, &ws).await;
    assert!(s == 403 || s == 404, "{s}");
}
