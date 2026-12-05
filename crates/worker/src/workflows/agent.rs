//! `AgentRun`: one per run. Ask the model for a turn, settle each call it makes (waiting for a
//! person where the gate says so), send the results back, and go on until the model is done or a
//! person stops it. What was said and done lives in the database; the history holds ids.
//!
//! Owns: `AgentRun`.
//! Not allowed: IO, the machine's clock, randomness.
use crate::activities::Activities;
use server::integrations::contract::{CallStep, Turn, agent};
use std::time::Duration;
use temporalio_common::{ActivityCloseTimeouts, RetryPolicy};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityOptions, SyncWorkflowContext, WorkflowContext, WorkflowContextView, WorkflowResult,
    workflows::select,
};
use uuid::Uuid;

#[workflow]
pub struct AgentRun {
    run: Uuid,
    /// An approval was decided since the flag was last lowered.
    decided: bool,
    cancelled: bool,
}

/// A step that is retried with growing pauses (or as long as an API asks) for half an hour.
fn options() -> ActivityOptions {
    ActivityOptions::with_close_timeouts(ActivityCloseTimeouts::ScheduleAndStartToClose {
        schedule_to_close: Duration::from_secs(30 * 60),
        start_to_close: Duration::from_secs(10 * 60),
    })
    .heartbeat_timeout(super::heartbeat_timeout())
    .retry_policy(
        RetryPolicy::builder()
            .initial_interval(Duration::from_secs(1))
            .maximum_interval(Duration::from_secs(60))
            .build(),
    )
    .build()
}

#[workflow_methods]
impl AgentRun {
    #[init]
    fn new(_ctx: &WorkflowContextView, input: agent::Input) -> Self {
        Self {
            run: input.run,
            decided: false,
            cancelled: false,
        }
    }

    #[run(name = "AgentRun")]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let run = ctx.state(|s| s.run);
        let given_up = |what: &str| (run, format!("the run stopped: {what} kept failing"));
        loop {
            if ctx.state(|s| s.cancelled) {
                break;
            }
            let turn = ctx
                .execute_activity(Activities::model_turn, run, options())
                .await;
            let calls = match turn {
                Ok(Turn::Calls { calls }) => calls,
                Ok(Turn::Over) => return Ok(()),
                Err(_) => {
                    let why = given_up("asking the model");
                    ctx.execute_activity(Activities::fail_run, why, options())
                        .await?;
                    return Ok(());
                }
            };
            for call in calls {
                loop {
                    if ctx.state(|s| s.cancelled) {
                        break;
                    }
                    // Lowered before looking: a decision made while we look is not missed.
                    ctx.state_mut(|s| s.decided = false);
                    let step = ctx
                        .execute_activity(Activities::act, (run, call), options())
                        .await;
                    match step {
                        Ok(CallStep::Settled) => break,
                        Ok(CallStep::Waiting { expires_in_ms }) => {
                            // A second past its end, so that looking finds it expired.
                            let wait = Duration::from_millis(expires_in_ms + 1_000);
                            let mut expiry = ctx.timer(wait);
                            select! {
                                _ = expiry => (),
                                _ = ctx.wait_condition(|s: &Self| s.decided || s.cancelled) => (),
                            };
                        }
                        Err(_) => {
                            let why = given_up("acting");
                            ctx.execute_activity(Activities::fail_run, why, options())
                                .await?;
                            return Ok(());
                        }
                    }
                }
            }
            if ctx.state(|s| s.cancelled) {
                break;
            }
            ctx.execute_activity(Activities::finish_turn, run, options())
                .await?;
        }
        ctx.execute_activity(Activities::cancel_run, run, options())
            .await?;
        Ok(())
    }

    /// The run was asked for: starting is all there is to do.
    #[signal(name = "start")]
    pub fn start(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {}

    #[signal(name = "decided")]
    pub fn decided(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {
        self.decided = true;
    }

    #[signal(name = "cancel")]
    pub fn cancel(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {
        self.cancelled = true;
    }
}
