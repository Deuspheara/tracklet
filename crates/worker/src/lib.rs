//! The worker: the process that runs our Temporal workflows and their activities. Workflows
//! decide the order of steps and the waits; activities do the work, through the same code and
//! the same sync engine as the server.
//!
//! Owns: `run`. Parts: `workflows` (deterministic, no IO), `activities`, `cli` (the command line).
//! Not allowed: serving requests, or workflows that touch the outside world themselves.
pub mod activities;
pub mod cli;
pub mod workflows;

use server::AppState;
use std::time::Duration;
use temporalio_client::Client;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};

/// How often the worker says it is alive.
const HEARTBEAT: Duration = Duration::from_secs(30);
/// Activities started a second at most: after an outage the waiting work arrives paced.
const ACTIVITIES_A_SECOND: f64 = 50.0;
/// How long running activities get to finish when the worker is told to stop.
const GRACE: Duration = Duration::from_secs(20);

/// Serve `queue` until `stop` resolves.
pub async fn run(
    st: AppState,
    client: Client,
    queue: &str,
    stop: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let activities = activities::Activities::new(st.clone());
    let mut options = WorkerOptions::new(queue)
        .register_activities(activities)
        .register_workflow::<workflows::sync::ConnectionSync>()?
        .register_workflow::<workflows::agent::AgentRun>()?
        .build();
    options.max_worker_activities_per_second = Some(ACTIVITIES_A_SECOND);
    options.graceful_shutdown_period = Some(GRACE);
    let runtime = Runtime::from_current_tokio(Default::default())?;
    let mut worker = Worker::new(&runtime, client, options)?;
    let shutdown = worker.shutdown_handle();
    tokio::spawn(async move {
        stop.await;
        shutdown();
    });
    let alive = tokio::spawn(async move {
        loop {
            if let Err(e) = server::integrations::alerts::heartbeat(&st.pg, "worker").await {
                tracing::warn!(error = %e, "could not say the worker is alive");
            }
            tokio::time::sleep(HEARTBEAT).await;
        }
    });
    let served = worker.run().await;
    alive.abort();
    Ok(served?)
}
