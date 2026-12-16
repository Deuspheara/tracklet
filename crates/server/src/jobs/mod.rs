//! The server's periodic jobs, each run by one replica at a time (`leader`): snapshots and
//! compaction, pruning, automations and recurring issues (every 10 minutes), reminders and
//! notification mails (every minute), phone pushes and Slack messages (10 s), outgoing webhooks
//! (5 s), cancelling deleted accounts' subscriptions (5 minutes), comparing payments with Stripe
//! (once a night), handing
//! signals to Temporal (2 s) and telling the operator what stopped (every minute).
//!
//! Owns: the loops and their periods. Entry points: `spawn`, `every`, `Leader`.
//! Not allowed: work that every replica needs for itself (warming its read cache, say).
mod leader;

pub use leader::{Job, Leader};

use crate::billing::BillingConfig;
use crate::clock::now_ms;
use crate::push::Senders;
use crate::state::AppState;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;
use sync_server::Store;
use tokio::time::Instant;

/// How soon a replica that does not run a job looks again whether it should.
const RETRY: Duration = Duration::from_secs(15);

/// Start every job. `senders`: pushes are sent only where the server was given keys.
pub fn spawn(st: &AppState, senders: Senders) {
    let leader = Arc::new(Leader::new(&st.pg));
    let minutes = |n: u64| Duration::from_secs(60 * n);
    let seconds = Duration::from_secs;

    let s = st.clone();
    tokio::spawn(every(
        leader.clone(),
        Job::Maintenance,
        minutes(10),
        move || maintenance(s.clone()),
    ));
    // Looked at every minute: a reminder set for "in an hour" should come in an hour.
    let s = st.clone();
    tokio::spawn(every(
        leader.clone(),
        Job::Reminders,
        minutes(1),
        move || reminders(s.clone()),
    ));
    // Phones hear of their inbox within seconds.
    if senders.any() {
        let (s, senders) = (st.clone(), Arc::new(senders));
        tokio::spawn(every(leader.clone(), Job::Push, seconds(10), move || {
            push(s.clone(), senders.clone())
        }));
    }
    // Outgoing webhooks leave within seconds of a change.
    let s = st.clone();
    tokio::spawn(every(
        leader.clone(),
        Job::Webhooks,
        st.cfg.webhook_period,
        move || webhooks(s.clone()),
    ));
    // Deliveries gathered for a moment reach their workflow as one signal.
    if st.integrations.temporal.is_some() {
        let s = st.clone();
        tokio::spawn(every(
            leader.clone(),
            Job::Dispatch,
            seconds(2),
            move || dispatch(s.clone()),
        ));
    }
    // Linked people hear of their inbox in Slack within seconds.
    if st.integrations.slack.is_some() {
        let s = st.clone();
        tokio::spawn(every(leader.clone(), Job::Chat, seconds(10), move || {
            chat(s.clone())
        }));
    }
    // A subscription the provider did not cancel when its account was deleted is tried again.
    if matches!(st.cfg.billing, BillingConfig::Stripe(_)) {
        let s = st.clone();
        tokio::spawn(every(leader.clone(), Job::Billing, minutes(5), move || {
            billing(s.clone())
        }));
        // Payments whose news never arrived are put right once a night.
        let (s, done) = (st.clone(), Arc::new(AtomicI64::new(-1)));
        tokio::spawn(every(
            leader.clone(),
            Job::Reconcile,
            minutes(30),
            move || reconcile(s.clone(), done.clone()),
        ));
    }
    let (s, started) = (st.clone(), std::time::Instant::now());
    tokio::spawn(every(leader, Job::Alerts, minutes(1), move || {
        alerts(s.clone(), started)
    }));
}

/// Run `pass` now and then every `period`, for as long as this replica is the one that runs
/// `job`. A pass that overruns its period is followed by the next at once, never by several.
pub async fn every<F, Fut>(leader: Arc<Leader>, job: Job, period: Duration, mut pass: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = ()>,
{
    let mut next = Instant::now();
    loop {
        tokio::time::sleep_until(next).await;
        if leader.holds(job).await {
            pass().await;
            next = (next + period).max(Instant::now());
        } else {
            next = Instant::now() + period.min(RETRY);
        }
    }
}

/// Snapshots and compaction, expired sign-in data, old deliveries, automatic closing and
/// archiving, recurring issues.
async fn maintenance(st: AppState) {
    if let Err(e) = crate::passkeys::prune(&st.pg).await {
        tracing::warn!(error = %e, "old passkey questions and restore keys could not be pruned");
    }
    if let Err(e) = crate::second_factor::prune(&st.pg).await {
        tracing::warn!(error = %e, "unfinished sign-ins could not be pruned");
    }
    if let Err(e) = crate::signin::prune(&st.pg).await {
        tracing::warn!(?e, "pruning expired sign-in data failed");
    }
    if let Err(e) = crate::github::prune(&st.pg).await {
        tracing::warn!(?e, "pruning old webhook deliveries failed");
    }
    if let Err(e) = crate::outgoing::prune(&st, now_ms()).await {
        tracing::warn!(?e, "pruning sent webhooks failed");
    }
    if let Err(e) = crate::integrations::sync::prune(&st.pg).await {
        tracing::warn!(?e, "pruning old deliveries failed");
    }
    if let Err(e) = crate::integrations::slack::prune(&st.pg).await {
        tracing::warn!(?e, "pruning Slack's request records failed");
    }
    if let Err(e) = crate::ai::prune(&st.pg).await {
        tracing::warn!(?e, "closing old approvals and runs' messages failed");
    }
    if let Err(e) = crate::change_origins::prune(&st.pg).await {
        tracing::warn!(?e, "pruning change origins failed");
    }
    if let Err(e) = crate::inbound::prune(&st.pg).await {
        tracing::warn!(error = %e, "inbound mail prune failed");
    }
    if let Err(e) = crate::oauth::prune(&st.pg).await {
        tracing::warn!(?e, "pruning expired OAuth requests and tokens failed");
    }
    for ws in st.store.list_workspaces().await.unwrap_or_default() {
        match st.engine.run_automations(ws).await {
            Ok(done) if done != Default::default() => {
                tracing::info!(%ws, ?done, "automations ran");
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(?e, %ws, "automations failed"),
        }
        match st.engine.run_recurrences(ws).await {
            Ok(0) => {}
            Ok(filed) => tracing::info!(%ws, filed, "recurring issues filed"),
            Err(e) => tracing::warn!(?e, %ws, "recurring issues failed"),
        }
        match crate::billing::erase_unlisted(&st, ws).await {
            Ok(0) => {}
            Ok(erased) => tracing::info!(%ws, erased, "unattached files erased"),
            Err(e) => tracing::warn!(error = %e, %ws, "erasing unattached files failed"),
        }
        if let Err(e) = crate::snapshots::compact(&st, ws).await {
            tracing::warn!(?e, %ws, "snapshot/compaction failed");
        }
    }
}

async fn billing(st: AppState) {
    if let Err(e) = crate::billing_stripe::cancel_due(&st).await {
        tracing::warn!(error = %e, "cancelling subscriptions failed");
    }
}

/// The hour (UTC) the nightly comparison with Stripe runs from.
const NIGHT: i64 = 2;

/// The day to compare for at `now` (Unix seconds), unless that of `done` still holds. A server
/// that starts later in the day compares at once, and one that failed tries again.
fn night(now: i64, done: i64) -> Option<i64> {
    let day = now.div_euclid(86_400);
    (day != done && now.rem_euclid(86_400) >= NIGHT * 3600).then_some(day)
}

/// `done`: the last day whose comparison went through.
async fn reconcile(st: AppState, done: Arc<AtomicI64>) {
    let Some(day) = night(now_ms() / 1000, done.load(Ordering::Relaxed)) else {
        return;
    };
    if !crate::billing_stripe::reconcile(&st).await.failed {
        done.store(day, Ordering::Relaxed);
    }
}

async fn reminders(st: AppState) {
    for ws in st.store.list_workspaces().await.unwrap_or_default() {
        if let Err(e) = st.engine.run_reminders(ws).await {
            tracing::warn!(?e, %ws, "reminders failed");
        }
        match crate::notify_mail::run(&st, ws, now_ms()).await {
            Ok(0) => {}
            Ok(sent) => tracing::info!(%ws, sent, "notification mails sent"),
            Err(e) => tracing::warn!(?e, %ws, "notification mails failed"),
        }
    }
    if let Err(e) = crate::reports::run(&st).await {
        tracing::warn!(?e, "content reports could not be mailed");
    }
}

async fn push(st: AppState, senders: Arc<Senders>) {
    for ws in st.store.list_workspaces().await.unwrap_or_default() {
        if let Err(e) = crate::push::run(&st, senders.as_ref(), ws, now_ms()).await {
            tracing::warn!(?e, %ws, "push notifications failed");
        }
    }
}

async fn chat(st: AppState) {
    for ws in st.store.list_workspaces().await.unwrap_or_default() {
        if let Err(e) = crate::integrations::slack::notify::run(&st, ws, now_ms()).await {
            tracing::warn!(?e, %ws, "Slack messages failed");
        }
    }
}

async fn webhooks(st: AppState) {
    if let Err(e) = crate::outgoing::run(&st, now_ms()).await {
        tracing::warn!(?e, "sending webhooks failed");
    }
}

async fn dispatch(st: AppState) {
    if let Err(e) = crate::integrations::outbox::dispatch(&st).await {
        tracing::warn!(error = %e, "Temporal did not take a signal: it is kept");
    }
}

async fn alerts(st: AppState, started: std::time::Instant) {
    if let Err(e) = crate::integrations::alerts::check(&st, started).await {
        tracing::warn!(?e, "could not check the background work");
    }
}

#[cfg(test)]
mod tests {
    use super::night;

    #[test]
    fn the_comparison_runs_once_a_day_from_the_night() {
        let at = |day: i64, hour: i64| day * 86_400 + hour * 3600;
        assert_eq!(night(at(10, 1), 9), None);
        assert_eq!(night(at(10, 2), 9), Some(10));
        assert_eq!(night(at(10, 23), 9), Some(10), "a server started late");
        assert_eq!(night(at(10, 3), 10), None, "done today");
        assert_eq!(night(at(11, 2), 10), Some(11));
    }
}
