//! One replica at a time runs a periodic job, and another takes over when it is gone.
use server::jobs::{Job, Leader, every};
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Waits for `leader` to get `job`: Postgres frees a closed connection's locks a moment later.
async fn takes_over(leader: &Leader, job: Job) -> bool {
    for _ in 0..100 {
        if leader.holds(job).await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

#[sqlx::test(migrations = false)]
async fn one_replica_holds_each_job(pool: PgPool) {
    let (first, second) = (Leader::new(&pool), Leader::new(&pool));
    assert!(first.holds(Job::Reminders).await);
    assert!(!second.holds(Job::Reminders).await);
    // Asking again changes nothing, and each job is its own.
    assert!(first.holds(Job::Reminders).await);
    assert!(second.holds(Job::Webhooks).await);
    assert!(!first.holds(Job::Webhooks).await);
    // A replica that stops hands over what it held, and nothing else changes.
    drop(first);
    assert!(takes_over(&second, Job::Reminders).await);
    assert!(second.holds(Job::Webhooks).await);
}

#[sqlx::test(migrations = false)]
async fn a_lost_connection_gives_up_its_jobs(pool: PgPool) {
    let (first, second) = (Leader::new(&pool), Leader::new(&pool));
    assert!(first.holds(Job::Maintenance).await);
    // The database ends the session that holds the lock, as a restart or a cut network would.
    let ended = sqlx::query_scalar!(
        r#"SELECT pg_terminate_backend(pid, 5000) AS "ended!" FROM pg_locks
           WHERE locktype = 'advisory' AND objsubid = 2
             AND database = (SELECT oid FROM pg_database WHERE datname = current_database())"#
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(ended, vec![true]);
    assert!(takes_over(&second, Job::Maintenance).await);
    // The first notices before it runs another pass, and does not take the job back.
    assert!(!first.holds(Job::Maintenance).await);
    // Once the second is gone, the first connects again and takes over.
    drop(second);
    assert!(takes_over(&first, Job::Maintenance).await);
}

#[sqlx::test(migrations = false)]
async fn only_one_loop_passes_until_it_stops(pool: PgPool) {
    let period = Duration::from_millis(50);
    let start = |count: Arc<AtomicUsize>| {
        let leader = Arc::new(Leader::new(&pool));
        tokio::spawn(every(leader, Job::Webhooks, period, move || {
            let count = count.clone();
            async move {
                count.fetch_add(1, Ordering::SeqCst);
            }
        }))
    };
    let counts: [Arc<AtomicUsize>; 2] = Default::default();
    let loops = counts.clone().map(start);
    tokio::time::sleep(Duration::from_millis(600)).await;
    let read = || counts.each_ref().map(|c| c.load(Ordering::SeqCst));
    let before = read();
    let leading = usize::from(before[1] > before[0]);
    let standing_by = 1 - leading;
    assert!(before[leading] >= 4, "{before:?}");
    assert_eq!(before[standing_by], 0, "{before:?}");

    // Stop the replica that leads: the other starts passing.
    loops[leading].abort();
    let mut took_over = false;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        took_over = read()[standing_by] >= 2;
        if took_over {
            break;
        }
    }
    assert!(took_over, "{:?}", read());
    loops[standing_by].abort();
}
