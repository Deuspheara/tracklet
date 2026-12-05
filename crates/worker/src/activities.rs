//! The work itself. Each activity is safe to run again: it reads what is waiting from the
//! database and writes through code that changes nothing it already wrote.
//!
//! Owns: `Activities`.
//! Not allowed: product rules of its own: they are the server's.
use server::AppState;
use server::ai::runs::{self, RunError};
use server::integrations::contract::{CallStep, SyncOutcome, Turn};
use server::integrations::sync::{self, SyncError};
use std::sync::Arc;
use std::time::Duration;
use temporalio_macros::activities;
use temporalio_sdk::ApplicationFailure;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use uuid::Uuid;

/// How often a long activity says it is still going; well within its heartbeat timeout.
fn beat() -> Duration {
    Duration::from_secs(5).min(crate::workflows::heartbeat_timeout() / 3)
}

pub struct Activities {
    st: AppState,
}

impl Activities {
    pub fn new(st: AppState) -> Self {
        Self { st }
    }
}

/// Run `work`, heartbeating while it goes: a worker that dies is noticed in seconds.
async fn beating<T>(ctx: &ActivityContext, work: impl Future<Output = T>) -> T {
    let mut work = std::pin::pin!(work);
    let mut beat = tokio::time::interval(beat());
    loop {
        tokio::select! {
            done = &mut work => return done,
            _ = beat.tick() => {
                if let Err(e) = ctx.record_heartbeat(()).await {
                    tracing::warn!(error = %e, "a heartbeat was not sent");
                }
            }
        }
    }
}

/// A failure to try again, no sooner than `wait` if given.
fn failed(
    e: impl std::error::Error + Send + Sync + 'static,
    wait: Option<Duration>,
) -> ActivityError {
    let failure = ApplicationFailure::builder(anyhow::Error::new(e));
    ActivityError::Application(Box::new(failure.maybe_next_retry_delay(wait).build()))
}

fn failure(e: SyncError) -> ActivityError {
    let wait = match &e {
        SyncError::Wait(wait) => Some(*wait),
        SyncError::Failed(_) => None,
    };
    failed(e, wait)
}

fn run_failure(e: RunError) -> ActivityError {
    let wait = match &e {
        RunError::Wait(wait) => Some(*wait),
        RunError::Retry(_) => None,
    };
    failed(e, wait)
}

#[activities]
impl Activities {
    /// Apply the deliveries waiting for a connection.
    #[activity(name = "apply_events")]
    pub async fn apply_events(
        self: Arc<Self>,
        ctx: ActivityContext,
        connection: Uuid,
    ) -> Result<SyncOutcome, ActivityError> {
        beating(&ctx, sync::apply_events(&self.st, connection))
            .await
            .map_err(failure)
    }

    /// Ask the provider what changed and apply it.
    #[activity(name = "reconcile")]
    pub async fn reconcile(
        self: Arc<Self>,
        ctx: ActivityContext,
        connection: Uuid,
    ) -> Result<SyncOutcome, ActivityError> {
        beating(&ctx, sync::reconcile(&self.st, connection))
            .await
            .map_err(failure)
    }

    /// Ask the model for the next turn of a run.
    #[activity(name = "model_turn")]
    pub async fn model_turn(
        self: Arc<Self>,
        ctx: ActivityContext,
        run: Uuid,
    ) -> Result<Turn, ActivityError> {
        beating(&ctx, runs::model_turn(&self.st, run))
            .await
            .map_err(run_failure)
    }

    /// Take one call of a run as far as it can go.
    #[activity(name = "act")]
    pub async fn act(
        self: Arc<Self>,
        ctx: ActivityContext,
        (run, call): (Uuid, Uuid),
    ) -> Result<CallStep, ActivityError> {
        beating(&ctx, runs::act(&self.st, run, call))
            .await
            .map_err(run_failure)
    }

    /// Send the results of a turn's calls.
    #[activity(name = "finish_turn")]
    pub async fn finish_turn(
        self: Arc<Self>,
        _ctx: ActivityContext,
        run: Uuid,
    ) -> Result<(), ActivityError> {
        runs::finish_turn(&self.st, run).await.map_err(run_failure)
    }

    #[activity(name = "cancel_run")]
    pub async fn cancel_run(
        self: Arc<Self>,
        _ctx: ActivityContext,
        run: Uuid,
    ) -> Result<(), ActivityError> {
        runs::cancel(&self.st, run).await.map_err(run_failure)
    }

    #[activity(name = "fail_run")]
    pub async fn fail_run(
        self: Arc<Self>,
        _ctx: ActivityContext,
        (run, problem): (Uuid, String),
    ) -> Result<(), ActivityError> {
        runs::fail(&self.st, run, &problem)
            .await
            .map_err(run_failure)
    }
}
