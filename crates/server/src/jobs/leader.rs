//! Who runs a job: the replica holding the job's Postgres session lock, on a connection kept
//! for nothing else. The lock goes when that connection does, so a replica that dies, stops or
//! is cut off hands its jobs over.
//!
//! Owns: `Leader`, `Job`. Entry points: `Leader::new`, `Leader::holds`.
//! Not allowed: relying on the lock as a fence. A pass already running when the connection is
//! lost goes on, beside the new holder's, as passes on every replica once did.
use sqlx::{Connection, PgConnection, PgPool, postgres::PgConnectOptions};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

/// First half of every job's lock key. Locks named by two numbers share no key with those
/// named by one (`reindex`, `github::webhook`).
const CLASS: i32 = 0x544c_4a42;
/// A database that does not answer in this long is treated as a lost connection.
const TIMEOUT: Duration = Duration::from_secs(5);

/// A periodic job. The number is the second half of its lock's key: never reuse one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Job {
    Maintenance = 1,
    Reminders = 2,
    Push = 3,
    Webhooks = 4,
    /// Handing signals to Temporal.
    Dispatch = 5,
    /// Telling the operator what stopped.
    Alerts = 6,
    /// People's own notifications sent to Slack (ADR 0032).
    Chat = 7,
    /// Cancelling the subscriptions of deleted accounts.
    Billing = 8,
    /// Comparing what is kept of payments with Stripe.
    Reconcile = 9,
}

impl Job {
    fn name(self) -> &'static str {
        match self {
            Job::Maintenance => "maintenance",
            Job::Reminders => "reminders",
            Job::Push => "push",
            Job::Webhooks => "webhooks",
            Job::Dispatch => "dispatch",
            Job::Alerts => "alerts",
            Job::Chat => "chat",
            Job::Billing => "billing",
            Job::Reconcile => "reconcile",
        }
    }
}

/// This replica's locks, all on one connection of its own (outside the pool).
pub struct Leader {
    options: Arc<PgConnectOptions>,
    session: Mutex<Session>,
}

#[derive(Default)]
struct Session {
    conn: Option<PgConnection>,
    /// Taken on `conn`. A session lock taken twice must be released twice, so each is taken once.
    held: HashSet<Job>,
}

impl Leader {
    /// For the database `pool` connects to. Connects when first asked.
    pub fn new(pool: &PgPool) -> Self {
        Self {
            options: pool.connect_options(),
            session: Mutex::default(),
        }
    }

    /// Does this replica run `job` now? Takes the job's lock if it is free. `false` whenever
    /// that cannot be established.
    pub async fn holds(&self, job: Job) -> bool {
        let mut session = self.session.lock().await;
        let answer = tokio::time::timeout(TIMEOUT, session.holds(&self.options, job)).await;
        let holds = match answer {
            Ok(Ok(holds)) => holds,
            Ok(Err(e)) => {
                tracing::warn!(error = %e, job = job.name(), "cannot tell who runs this job");
                session.lose();
                false
            }
            Err(_) => {
                tracing::warn!(
                    job = job.name(),
                    "the database did not say who runs this job"
                );
                session.lose();
                false
            }
        };
        metrics::gauge!("tracklet_job_leader", "job" => job.name()).set(f64::from(u8::from(holds)));
        holds
    }
}

impl Session {
    async fn holds(&mut self, options: &PgConnectOptions, job: Job) -> sqlx::Result<bool> {
        // A lock is ours only while its connection lives.
        if let Some(conn) = &mut self.conn
            && let Err(e) = conn.ping().await
        {
            tracing::warn!(error = %e, "lost the connection that held this replica's jobs");
            self.lose();
        }
        let conn = match &mut self.conn {
            Some(conn) => conn,
            none => none.insert(PgConnection::connect_with(options).await?),
        };
        if self.held.contains(&job) {
            return Ok(true);
        }
        let taken = sqlx::query_scalar!(
            r#"SELECT pg_try_advisory_lock($1, $2) AS "taken!""#,
            CLASS,
            job as i32
        )
        .fetch_one(conn)
        .await?;
        if taken {
            self.held.insert(job);
            tracing::info!(job = job.name(), "this replica now runs the job");
        }
        Ok(taken)
    }

    /// Close the connection without a word to it: Postgres then frees its locks.
    fn lose(&mut self) {
        self.conn = None;
        self.held.clear();
    }
}
