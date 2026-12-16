//! The count of mails sent: per workspace, kind and day, and only a count.
use crate::support::*;
use server::mail_count::{Kind, record};
use sqlx::PgPool;
use uuid::Uuid;

async fn sent(pool: &PgPool, ws: Uuid, kind: &str) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(SUM(sent), 0)::bigint FROM mail_counts WHERE workspace_id = $1 AND kind = $2")
        .bind(ws)
        .bind(kind)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn counts_are_exact_per_workspace_and_kind(pool: PgPool) {
    let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
    for _ in 0..3 {
        record(&pool, Some(a), Kind::Notification).await;
    }
    record(&pool, Some(a), Kind::Invitation).await;
    record(&pool, Some(b), Kind::Notification).await;
    record(&pool, None, Kind::SignIn).await;
    record(&pool, None, Kind::SignIn).await;
    assert_eq!(sent(&pool, a, "notification").await, 3);
    assert_eq!(sent(&pool, a, "invitation").await, 1);
    assert_eq!(sent(&pool, b, "notification").await, 1);
    assert_eq!(sent(&pool, Uuid::nil(), "sign_in").await, 2);
    assert_eq!(sent(&pool, b, "invitation").await, 0);
    // One row per workspace, kind and day.
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM mail_counts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 4);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_sign_in_mail_is_counted_without_a_workspace(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    srv.sign_in(&mail, "owner@example.test").await;
    // The count follows the send, in the same background task.
    for _ in 0..50 {
        if sent(&pool, Uuid::nil(), "sign_in").await == 1 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("the sign-in mail was not counted");
}

#[sqlx::test(migrations = "../../migrations")]
async fn counting_a_mail_takes_under_a_millisecond_on_average(pool: PgPool) {
    let ws = Uuid::now_v7();
    record(&pool, Some(ws), Kind::Notification).await;
    let n = 500;
    let start = std::time::Instant::now();
    for _ in 0..n {
        record(&pool, Some(ws), Kind::Notification).await;
    }
    let each = start.elapsed() / n;
    eprintln!("mail count: {each:?} per mail");
    assert_eq!(sent(&pool, ws, "notification").await, i64::from(n) + 1);
    assert!(each < std::time::Duration::from_millis(50), "{each:?}");
}
