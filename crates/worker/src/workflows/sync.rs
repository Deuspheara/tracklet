//! `ConnectionSync`: one per connection, for as long as it exists. It applies deliveries when
//! told of them, reconciles when its timer is due or when asked, waits while the connection is
//! revoked, and starts a fresh history every hundred runs.
//!
//! Owns: `ConnectionSync`. The pending timer is kept across signals and replaced only when the
//! next run must come sooner: starting it again each time costs an action a batch.
//! Not allowed: IO, the machine's clock, randomness.
use crate::activities::Activities;
use server::integrations::contract::{SyncOutcome, sync};
use std::time::{Duration, UNIX_EPOCH};
use temporalio_common::{ActivityCloseTimeouts, RetryPolicy};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityOptions, ContinueAsNewOptions, SyncWorkflowContext, WorkflowContext,
    WorkflowContextView, WorkflowResult, workflows::select,
};
use uuid::Uuid;

/// Runs and batches in one history.
const PER_HISTORY: u32 = 100;
/// The wait after a run that failed for the whole of its time.
const AFTER_FAILURE_MS: u64 = 15 * 60 * 1000;

#[derive(Clone, Copy, Debug)]
enum Run {
    Events,
    Reconcile,
}

#[workflow]
pub struct ConnectionSync {
    input: sync::Input,
    events: bool,
    sync_now: bool,
    stop: bool,
}

/// A call that is retried with growing pauses (or as long as the provider asks) for an hour.
fn options() -> ActivityOptions {
    ActivityOptions::with_close_timeouts(ActivityCloseTimeouts::ScheduleAndStartToClose {
        schedule_to_close: Duration::from_secs(60 * 60),
        start_to_close: Duration::from_secs(15 * 60),
    })
    .heartbeat_timeout(super::heartbeat_timeout())
    .retry_policy(
        RetryPolicy::builder()
            .initial_interval(Duration::from_secs(1))
            .maximum_interval(Duration::from_secs(5 * 60))
            .build(),
    )
    .build()
}

fn now_ms(ctx: &WorkflowContext<ConnectionSync>) -> u64 {
    ctx.workflow_time()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

#[workflow_methods]
impl ConnectionSync {
    #[init]
    fn new(_ctx: &WorkflowContextView, input: sync::Input) -> Self {
        Self {
            input,
            events: false,
            sync_now: false,
            stop: false,
        }
    }

    #[run(name = "ConnectionSync")]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let connection: Uuid = ctx.state(|s| s.input.connection);
        let mut revoked = ctx.state(|s| s.input.revoked);
        // When the next reconciliation is due; at once for a new connection.
        let mut due: u64 = ctx.state(|s| s.input.next_at_ms).unwrap_or(0);
        // The timer waiting for it, with the time it was set for.
        let mut timer = None;
        let mut done = 0;
        loop {
            if ctx.state(|s| s.stop) {
                return Ok(());
            }
            let asked = ctx.state_mut(|s| std::mem::take(&mut s.sync_now));
            if asked {
                revoked = false;
            }
            // Deliveries mean nothing while revoked; a reconciliation reads them when it is back.
            let events = ctx.state_mut(|s| std::mem::take(&mut s.events)) && !revoked;
            let run = if asked || (!revoked && due <= now_ms(ctx)) {
                // A reconciliation applies what is waiting first.
                Some(Run::Reconcile)
            } else if events {
                Some(Run::Events)
            } else {
                None
            };
            let Some(run) = run else {
                if revoked {
                    timer = None;
                    ctx.wait_condition(|s: &Self| s.stop || s.sync_now).await?;
                    continue;
                }
                // A timer set for a later time than is now due is replaced.
                if timer.as_ref().is_none_or(|(at, _)| *at > due) {
                    let wait = Duration::from_millis(due.saturating_sub(now_ms(ctx)));
                    timer = Some((due, Box::pin(ctx.timer(wait))));
                }
                let Some((_, mut pending)) = timer.as_mut().map(|(at, t)| (*at, t.as_mut())) else {
                    continue;
                };
                let fired = select! {
                    _ = pending => true,
                    _ = ctx.wait_condition(|s: &Self| s.stop || s.sync_now || s.events) => false,
                };
                if fired {
                    timer = None;
                }
                continue;
            };
            let outcome = match run {
                Run::Events => {
                    ctx.execute_activity(Activities::apply_events, connection, options())
                        .await
                }
                Run::Reconcile => {
                    ctx.execute_activity(Activities::reconcile, connection, options())
                        .await
                }
            };
            let now = now_ms(ctx);
            match (outcome, run) {
                (Ok(SyncOutcome::Done { next_in_ms, .. }), Run::Reconcile) => {
                    due = now + next_in_ms;
                    timer = None;
                }
                (Ok(SyncOutcome::Done { next_in_ms, .. }), Run::Events) => {
                    due = due.min(now + next_in_ms);
                }
                (Ok(SyncOutcome::Revoked), _) => revoked = true,
                (Ok(SyncOutcome::Gone), _) => return Ok(()),
                // Given up after an hour of trying: the next reconciliation converges.
                (Err(_), _) => {
                    due = now + AFTER_FAILURE_MS;
                    timer = None;
                }
            }
            done += 1;
            let quiet = ctx.state(|s| !s.stop && !s.sync_now && !s.events);
            if done >= PER_HISTORY && quiet {
                let next = sync::Input {
                    connection,
                    next_at_ms: Some(due),
                    revoked,
                };
                ctx.continue_as_new(next, ContinueAsNewOptions::default())?;
            }
        }
    }

    #[signal(name = "event")]
    pub fn event(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {
        self.events = true;
    }

    #[signal(name = "sync_now")]
    pub fn sync_now(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {
        self.sync_now = true;
    }

    #[signal(name = "stop")]
    pub fn stop(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {
        self.stop = true;
    }
}
