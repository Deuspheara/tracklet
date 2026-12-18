//! What is deleted after its period, and what has to stay (TRK-471). Invented data only.
use crate::ai::{Rig, rig};
use crate::approval_diff::{asking_first, asks};
use crate::billing::{can_run, ok, sign_in, workspace};
use crate::signature::{approve, line};
use crate::support::{replica, text as text_of};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, NewCall};
use server::billing::BillingConfig;
use sqlx::PgPool;
use tools::Grant;
use uuid::Uuid;

async fn sql(rig: &Rig, text: &'static str) {
    sqlx::query(text).execute(&rig.srv.state.pg).await.unwrap();
}

async fn count(rig: &Rig, text: &'static str) -> i64 {
    sqlx::query_scalar(text)
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap()
}

/// Everything the agent did and said, moved `days` into the past.
async fn age(rig: &Rig, days: i32) {
    for table in ["ai_runs", "ai_messages", "ai_tool_calls"] {
        let text =
            format!("UPDATE {table} SET created_at = created_at - make_interval(days => $1)");
        sqlx::query(sqlx::AssertSqlSafe(text))
            .bind(days)
            .execute(&rig.srv.state.pg)
            .await
            .unwrap();
    }
}

async fn prune(rig: &Rig) {
    server::ai::prune(&rig.srv.state.pg).await.unwrap();
}

async fn a_read(rig: &Rig, run: Option<Uuid>) {
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: false,
        },
        run,
        token: None,
        app_grant: None,
        tool: "get_issue".into(),
        input: json!({"issue": "ENG-1"}),
        model_ref: None,
    };
    calls::start(&rig.srv.state, call).await.unwrap();
}

const ASKED: &str = "SELECT count(*) FROM ai_runs WHERE prompt <> ''";
const CALLS: &str = "SELECT count(*) FROM ai_tool_calls";

#[sqlx::test(migrations = "../../migrations")]
async fn what_was_asked_goes_after_90_days_and_actions_after_a_year(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let run = rig.a_run(rig.me).await;
    a_read(&rig, Some(run)).await;
    sql(
        &rig,
        "UPDATE ai_runs SET status = 'done', summary = 'invented answer',
             recap = '{\"left\": \"nothing\"}', cost_micro_usd = 7",
    )
    .await;

    age(&rig, 89).await;
    prune(&rig).await;
    assert_eq!(count(&rig, ASKED).await, 1);

    age(&rig, 2).await;
    prune(&rig).await;
    assert_eq!(count(&rig, ASKED).await, 0);
    let text = "SELECT count(*) FROM ai_runs WHERE summary IS NOT NULL OR recap IS NOT NULL";
    assert_eq!(count(&rig, text).await, 0);
    assert_eq!(count(&rig, "SELECT count(*) FROM ai_messages").await, 0);
    // The run stays with what it cost, and the action with what it was given.
    let paid = "SELECT count(*) FROM ai_runs WHERE cost_micro_usd = 7";
    assert_eq!(count(&rig, paid).await, 1);
    let given = "SELECT count(*) FROM ai_tool_calls WHERE input <> '{}'";
    assert_eq!(count(&rig, given).await, 1);

    age(&rig, 275).await;
    prune(&rig).await;
    assert_eq!(count(&rig, CALLS).await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_chat_in_use_keeps_what_it_holds_until_90_days_without_a_request(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let old = rig.a_run(rig.me).await;
    a_read(&rig, Some(old)).await;
    age(&rig, 400).await;
    let next = rig.a_run(rig.me).await;
    sqlx::query("UPDATE ai_runs SET chat = $1 WHERE id = $2")
        .bind(old)
        .bind(next)
        .execute(&rig.srv.state.pg)
        .await
        .unwrap();
    prune(&rig).await;
    // The chat goes on: what was said and done in it stays, however old.
    assert_eq!(count(&rig, ASKED).await, 2);
    assert_eq!(count(&rig, CALLS).await, 1);

    age(&rig, 91).await;
    prune(&rig).await;
    assert_eq!(count(&rig, ASKED).await, 0);
    assert_eq!(count(&rig, CALLS).await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_a_run_reported_goes_with_its_answer(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let run = rig.a_run(rig.me).await;
    a_read(&rig, Some(run)).await;
    sql(&rig, "UPDATE ai_tool_calls SET tool = 'report'").await;
    age(&rig, 91).await;
    prune(&rig).await;
    // The preview stays: it is what keeps a read out of the list of actions.
    let said = "SELECT count(*) FROM ai_tool_calls WHERE input <> '{}' OR preview IS NULL";
    assert_eq!(count(&rig, said).await, 0);
    assert_eq!(count(&rig, CALLS).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_batch_approval_stays_for_the_changes_it_let_through(pool: PgPool) {
    let rig = asking_first(pool, 2).await;
    let run = rig.a_run(rig.me).await;
    let input = json!({"issue": "ENG-1", "state": "Done"});
    let (first, asked) = asks(&rig, Some(run), "move_state", input).await;
    approve(&rig, first, &asked, json!({"approve": true, "batch": 3})).await;
    let call = NewCall {
        id: Uuid::now_v7(),
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run: Some(run),
        token: None,
        app_grant: None,
        tool: "move_state".into(),
        input: json!({"issue": "ENG-2", "state": "Done"}),
        model_ref: None,
    };
    calls::start(&rig.srv.state, call).await.unwrap();
    let before = line(&rig, &rig.owner, "ENG-2", "state_id").await;
    assert_eq!(before["signature"]["how"], "batch", "{before}");

    age(&rig, 366).await;
    prune(&rig).await;
    let after = line(&rig, &rig.owner, "ENG-2", "state_id").await;
    assert_eq!(after["signature"], before["signature"], "{after}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_history_still_says_who_did_and_approved_a_change_after_a_year(pool: PgPool) {
    let rig = asking_first(pool, 1).await;
    let input = json!({"issue": "ENG-1", "state": "Done"});
    let (id, asked) = asks(&rig, None, "move_state", input).await;
    approve(&rig, id, &asked, json!({"approve": true})).await;
    a_read(&rig, None).await;
    let before = line(&rig, &rig.owner, "ENG-1", "state_id").await;
    assert_eq!(before["signature"]["validated_by"], "ada", "{before}");

    age(&rig, 366).await;
    prune(&rig).await;
    prune(&rig).await;

    // The read signs nothing and goes; the change keeps its signature and loses its content.
    assert_eq!(count(&rig, CALLS).await, 1);
    let content = "SELECT count(*) FROM ai_tool_calls
                   WHERE input <> '{}' OR result IS NOT NULL OR preview IS NOT NULL
                      OR undo IS NOT NULL";
    assert_eq!(count(&rig, content).await, 0);
    let said = "SELECT count(*) FROM ai_approvals WHERE why <> '' OR preview <> '{}'";
    assert_eq!(count(&rig, said).await, 0);
    let after = line(&rig, &rig.owner, "ENG-1", "state_id").await;
    assert_eq!(after["signature"], before["signature"], "{after}");
    assert_ne!(after["signature"], J::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_an_invitation_nobody_accepted_goes_30_days_after_it_expired(pool: PgPool) {
    let rig = rig(pool, 1).await;
    for (email, expired_days, accepted) in [
        ("kept@example.test", 29, false),
        ("gone@example.test", 31, false),
        ("joined@example.test", 400, true),
    ] {
        sqlx::query(
            "INSERT INTO invitations (token_hash, workspace_id, email, role, invited_by, expires_at,
                                      accepted_at)
             VALUES (convert_to($1, 'UTF8'), $2, $1, 2, $3, now() - make_interval(days => $4),
                     CASE WHEN $5 THEN now() END)",
        )
        .bind(email)
        .bind(rig.ws)
        .bind(rig.me)
        .bind(expired_days)
        .bind(accepted)
        .execute(&rig.srv.state.pg)
        .await
        .unwrap();
    }
    server::signin::prune(&rig.srv.state.pg).await.unwrap();
    let left: Vec<String> = sqlx::query_scalar(
        "SELECT email::text FROM invitations WHERE email LIKE '%@example.test' ORDER BY 1",
    )
    .fetch_all(&rig.srv.state.pg)
    .await
    .unwrap();
    assert_eq!(left, ["joined@example.test", "kept@example.test"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_old_chat_says_it_was_deleted_and_a_large_backlog_goes_whole(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let run = rig.a_run(rig.me).await;
    sql(&rig, "UPDATE ai_runs SET status = 'done'").await;
    sql(
        &rig,
        "INSERT INTO ai_messages (run_id, seq, role, content)
         SELECT id, n, 'user', '[]' FROM ai_runs, generate_series(1, 2500) n",
    )
    .await;
    age(&rig, 91).await;
    prune(&rig).await;
    assert_eq!(count(&rig, "SELECT count(*) FROM ai_messages").await, 0);

    let gone = "Deleted after 90 days";
    for (path, field) in [
        ("/chats".to_string(), "/chats/0/title"),
        (format!("/chats/{run}"), "/turns/0/prompt"),
        (String::new(), "/runs/0/prompt"),
        (format!("/runs/{run}"), "/prompt"),
    ] {
        let path = format!("/workspaces/{}/ai{path}", rig.ws);
        let (status, body) = rig
            .srv
            .call(Method::GET, &path, Some(&rig.owner), None)
            .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body.pointer(field), Some(&json!(gone)), "{path}: {body}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_turn_from_long_ago_still_feeds_a_chat_in_use(pool: PgPool) {
    // A model that keeps what it was sent.
    let sent = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let keep = sent.clone();
    let answer = move |body: String| {
        *keep.lock().unwrap() = body;
        async {
            axum::Json(json!({
                "model": "claude-opus-5-5",
                "stop_reason": "end_turn",
                "content": [{ "type": "text", "text": "Done." }],
                "usage": { "input_tokens": 1, "output_tokens": 1 },
            }))
        }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().route("/v1/messages", axum::routing::post(answer));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let srv = replica(pool.clone(), |c| {
        can_run(c, &[]);
        c.billing = BillingConfig::Off;
        c.model.as_mut().unwrap().api_url = url.clone();
    })
    .await;
    let owner = sign_in(&srv, "owner@example.test").await;
    let (ws, _) = workspace(&srv, &owner, "mine").await;
    let path = format!("/workspaces/{ws}/ai/runs");
    let first = Some(json!({ "prompt": "The invented word is heliotrope" }));
    let first = ok(&srv, Method::POST, &path, &owner, first).await;
    for text in [
        "UPDATE ai_runs SET status = 'done', created_at = now() - interval '400 days'",
        "UPDATE ai_messages SET created_at = now() - interval '400 days'",
    ] {
        sqlx::query(text).execute(&pool).await.unwrap();
    }
    let next = Some(json!({ "prompt": "Which word was it?", "chat": first["id"] }));
    let next = ok(&srv, Method::POST, &path, &owner, next).await;

    server::ai::prune(&pool).await.unwrap();
    server::ai::runs::model_turn(&srv.state, text_of(&next["id"]).parse().unwrap())
        .await
        .unwrap();
    let sent = sent.lock().unwrap().clone();
    assert!(sent.contains("heliotrope"), "{sent}");
}
