//! What the AI's defences stopped, counted for each workspace, and the alert on a peak (TRK-417).
use crate::ai::{Rig, rig};
use serde_json::json;
use server::ai::security;
use server::integrations::alerts;
use sqlx::PgPool;
use std::time::Instant;

/// `n` calls the server refuses: a key that may only read asks to write.
async fn refused(rig: &Rig, key: &str, n: usize) {
    for _ in 0..n {
        let input = json!({"issue": "ENG-1", "pull_request": "acme/app#1"});
        let no = rig.call(key, "link_pr_to_issue", input).await;
        assert_eq!(no["status"], "refused", "{no}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_peak_of_refusals_is_counted_and_told_without_names(pool: PgPool) {
    let rig = rig(pool.clone(), 1).await;
    let reader = rig.key_for(&rig.owner, "read").await;
    let started = Instant::now();
    refused(&rig, &reader, 19).await;
    assert_eq!(alerts::check(&rig.srv.state, started).await.unwrap(), 0);
    refused(&rig, &reader, 1).await;
    assert_eq!(alerts::check(&rig.srv.state, started).await.unwrap(), 1);
    // Once a day.
    assert_eq!(alerts::check(&rig.srv.state, started).await.unwrap(), 0);

    let slug: String = sqlx::query_scalar("SELECT slug FROM workspaces_index")
        .fetch_one(&pool)
        .await
        .unwrap();
    let words = security::peak(&pool).await.unwrap().unwrap();
    assert!(!words.contains(&slug), "{words}");

    // What the operator reads: counts for each workspace, and nothing that was said.
    let lines = security::report(&pool, 1).await.unwrap();
    assert_eq!(lines[1], format!("{slug}\t20\t0\t0"), "{lines:?}");

    // A day-old refusal is not of this hour.
    sqlx::query("UPDATE ai_tool_calls SET finished_at = now() - interval '2 hours'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(security::peak(&pool).await.unwrap(), None);
}
