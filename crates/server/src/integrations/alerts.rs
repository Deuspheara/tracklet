//! Telling the operator when background work stops moving or fails. The production stack runs no
//! monitoring of its own, so the server looks at the few things that matter and mails
//! `OPERATOR_ALERT_EMAIL` (or `SUPPORT_EMAIL`), once a day for each.
//!
//! Owns: `check`, `note`, `heartbeat`, `BAD_SIGNATURE`, `PAYMENTS_UNCHECKED`. Tables: `operator_alerts`,
//! `service_heartbeats`.
//! Not allowed: naming a workspace, a person or content in what is mailed.
use crate::state::AppState;
use sqlx::PgPool;
use std::time::{Duration, Instant};

/// A delivery to the app's webhook whose signature was wrong.
pub const BAD_SIGNATURE: &str = "bad_signature";
/// A comparison of payments with Stripe that did not go through.
pub const PAYMENTS_UNCHECKED: &str = "payments_unchecked";
/// A signal waiting this long means Temporal is not taking work.
const STUCK_SECS: f64 = 5.0 * 60.0;
/// A worker not seen this long is not working.
const SILENT_SECS: f64 = 2.0 * 60.0;
/// Right after a start the worker may not have been seen yet.
const SETTLE: Duration = Duration::from_secs(5 * 60);

/// Remember that `kind` happened just now (written at most once a minute).
pub async fn note(pg: &PgPool, kind: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO operator_alerts (kind, noted_at) VALUES ($1, now())
         ON CONFLICT (kind) DO UPDATE SET noted_at = now()
         WHERE operator_alerts.noted_at IS NULL
            OR operator_alerts.noted_at < now() - interval '1 minute'",
        kind
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// A background service says it is alive.
pub async fn heartbeat(pg: &PgPool, name: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO service_heartbeats (name, seen_at) VALUES ($1, now())
         ON CONFLICT (name) DO UPDATE SET seen_at = now()",
        name
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Whether `kind` was noted in the last hour.
async fn lately(pg: &PgPool, kind: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM operator_alerts
               WHERE kind = $1 AND noted_at > now() - interval '1 hour') AS "yes!""#,
        kind
    )
    .fetch_one(pg)
    .await
}

/// What is wrong now, each with the words to say it in.
async fn problems(st: &AppState, up: Duration) -> sqlx::Result<Vec<(&'static str, String)>> {
    let mut found = vec![];
    let refused = lately(&st.pg, BAD_SIGNATURE).await?;
    if refused {
        found.push((
            BAD_SIGNATURE,
            "A delivery to the GitHub App webhook had a wrong signature: the webhook secret \
             differs, or someone else is sending."
                .into(),
        ));
    }
    // A comparison that keeps failing is tried, and so noted, every half hour.
    let unchecked = lately(&st.pg, PAYMENTS_UNCHECKED).await?;
    if unchecked {
        found.push((
            PAYMENTS_UNCHECKED,
            "The nightly comparison of payments with Stripe failed, so a paid plan, seat or credit \
             may not have arrived. It is tried again until it goes through."
                .into(),
        ));
    }
    if let Some(words) = crate::ai::security::peak(&st.pg).await? {
        found.push(("ai_peak", words));
    }
    if st.integrations.temporal.is_none() {
        return Ok(found);
    }
    let stuck = sqlx::query_scalar!(
        r#"SELECT count(*) AS "waiting!" FROM workflow_outbox
           WHERE created_at < now() - make_interval(secs => $1)"#,
        STUCK_SECS
    )
    .fetch_one(&st.pg)
    .await?;
    if stuck > 0 {
        found.push((
            "outbox_stuck",
            format!(
                "{stuck} signals have waited over five minutes: Temporal is not taking work, so \
                 integrations are delayed."
            ),
        ));
    }
    let silent = sqlx::query_scalar!(
        r#"SELECT NOT EXISTS(SELECT 1 FROM service_heartbeats
               WHERE name = 'worker' AND seen_at > now() - make_interval(secs => $1)) AS "yes!""#,
        SILENT_SECS
    )
    .fetch_one(&st.pg)
    .await?;
    if silent && up > SETTLE {
        found.push((
            "worker_silent",
            "The worker has not been seen for two minutes: connections are not syncing.".into(),
        ));
    }
    let floor = st.cfg.sync_times.floor.as_secs_f64() + 3600.0;
    let overdue = sqlx::query_scalar!(
        r#"SELECT count(*) AS "late!" FROM connections
           WHERE revoked_at IS NULL
             AND coalesce(synced_at, created_at) < now() - make_interval(secs => $1)"#,
        floor
    )
    .fetch_one(&st.pg)
    .await?;
    if overdue > 0 {
        found.push((
            "connections_overdue",
            format!("{overdue} connections are over an hour past their longest wait for a sync."),
        ));
    }
    Ok(found)
}

/// Mail the operator about every problem not mailed in the last day. `started`: when this
/// process did. Answers how many were mailed (or, with nobody to mail, logged).
pub async fn check(st: &AppState, started: Instant) -> anyhow::Result<usize> {
    let mut told = 0;
    for (kind, words) in problems(st, started.elapsed()).await? {
        // One row says when it was last told: whoever moves it tells.
        let mine = sqlx::query!(
            "INSERT INTO operator_alerts (kind, sent_at) VALUES ($1, now())
             ON CONFLICT (kind) DO UPDATE SET sent_at = now()
             WHERE operator_alerts.sent_at IS NULL
                OR operator_alerts.sent_at < now() - interval '1 day'",
            kind
        )
        .execute(&st.pg)
        .await?;
        if mine.rows_affected() == 0 {
            continue;
        }
        tracing::warn!(kind, "{words}");
        told += 1;
        let to = st
            .cfg
            .alert_email
            .as_ref()
            .or(st.cfg.support_email.as_ref());
        if let Some(to) = to {
            let mail = crate::mail::operator_message(&st.cfg.public_url, &words);
            let sent = st.mailer.send(to, mail).await;
            if sent.is_ok() {
                crate::mail_count::record(&st.pg, None, crate::mail_count::Kind::Operator).await;
            }
            if let Err(e) = sent {
                tracing::warn!(error = %e, "the operator could not be mailed");
                sqlx::query!(
                    "UPDATE operator_alerts SET sent_at = NULL WHERE kind = $1",
                    kind
                )
                .execute(&st.pg)
                .await?;
            }
        }
    }
    Ok(told)
}
