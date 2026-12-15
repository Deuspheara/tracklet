//! Content reports (TRK-283): kept in `content_reports`, mailed to `SUPPORT_EMAIL`, removed after
//! 12 months.
//!
//! Without `SUPPORT_EMAIL` they are only kept. A mail that fails is tried again by the next pass.
//! Owns: `Report`, `file`, `run`, the table `content_reports`. Depends on: `mail`.
//! Not allowed: who may report what (see `web::moderation`).
use crate::{error::*, mail, state::AppState};
use axum::http::StatusCode;
use sqlx::Row as _;
use uuid::Uuid;

/// The most reports one person may file in an hour, over all workspaces.
const PER_HOUR: i64 = 10;
/// The most of the reported text that is kept, in characters.
const MAX_SNAPSHOT: usize = 2_000;
/// The most mails one pass sends.
const BATCH: i64 = 20;

pub struct Report {
    pub id: Uuid,
    pub workspace: Uuid,
    pub reporter: Uuid,
    pub author: Uuid,
    pub issue: Uuid,
    pub comment: Option<Uuid>,
    pub reason: &'static str,
    pub note: String,
    pub snapshot: String,
}

/// Keep a report. The same `id` again (a repeated request) is kept once.
pub async fn file(st: &AppState, report: Report) -> ApiResult<()> {
    let snapshot: String = report.snapshot.chars().take(MAX_SNAPSHOT).collect();
    let mut tx = st.pg.begin().await?;
    // One report of a person at a time, so that the count below holds.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 283))")
        .bind(report.reporter.to_string())
        .execute(&mut *tx)
        .await?;
    let found = sqlx::query(
        "SELECT count(*) FILTER (WHERE created_at > now() - interval '1 hour'),
                coalesce(bool_or(id = $2), false)
         FROM content_reports WHERE reporter_id = $1",
    )
    .bind(report.reporter)
    .bind(report.id)
    .fetch_one(&mut *tx)
    .await?;
    if found.try_get::<bool, _>(1)? {
        return Ok(());
    }
    if found.try_get::<i64, _>(0)? >= PER_HOUR {
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "too many reports for now: try again in an hour".into(),
        ));
    }
    sqlx::query(
        "INSERT INTO content_reports (id, workspace_id, reporter_id, author_id, issue_id,
             comment_id, reason, note, snapshot)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(report.id)
    .bind(report.workspace)
    .bind(report.reporter)
    .bind(report.author)
    .bind(report.issue)
    .bind(report.comment)
    .bind(report.reason)
    .bind(&report.note)
    .bind(snapshot)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Remove old reports and mail the ones not mailed yet. Answers how many mails went out.
pub async fn run(st: &AppState) -> anyhow::Result<usize> {
    sqlx::query("DELETE FROM content_reports WHERE created_at < now() - interval '12 months'")
        .execute(&st.pg)
        .await?;
    let Some(support) = st.cfg.support_email.as_deref() else {
        return Ok(0);
    };
    let waiting = sqlx::query(
        "SELECT r.id, r.workspace_id, r.reporter_id, r.author_id, r.issue_id, r.comment_id,
                r.reason, r.note, r.snapshot,
                coalesce(w.name, ''), coalesce(p.name, ''), coalesce(p.email, ''),
                coalesce(a.name, ''), coalesce(a.email, '')
         FROM content_reports r
         LEFT JOIN workspaces_index w ON w.workspace_id = r.workspace_id
         LEFT JOIN accounts p ON p.id = r.reporter_id
         LEFT JOIN accounts a ON a.id = r.author_id
         WHERE r.mailed_at IS NULL ORDER BY r.created_at LIMIT $1",
    )
    .bind(BATCH)
    .fetch_all(&st.pg)
    .await?;
    let mut sent = 0;
    for row in waiting {
        let id: Uuid = row.try_get(0)?;
        let (workspace, issue): (Uuid, Uuid) = (row.try_get(1)?, row.try_get(4)?);
        let comment: Option<Uuid> = row.try_get(5)?;
        let reporter: String = row.try_get(11)?;
        let person = |name: usize| -> sqlx::Result<String> {
            let (name, email): (String, String) = (row.try_get(name)?, row.try_get(name + 1)?);
            Ok(format!("{name} <{email}>"))
        };
        let comment = comment.map_or(String::new(), |c| format!("\nComment: {c}"));
        let facts = format!(
            "Report: {id}\nReason: {}\nReported by: {} ({})\nWritten by: {} ({})\n\
             Workspace: {} ({workspace})\nIssue: {issue}{comment}",
            row.try_get::<String, _>(6)?,
            person(10)?,
            row.try_get::<Uuid, _>(2)?,
            person(12)?,
            row.try_get::<Uuid, _>(3)?,
            row.try_get::<String, _>(9)?,
        );
        let note: String = row.try_get(7)?;
        let text: String = row.try_get(8)?;
        let message = mail::report_message(&st.cfg.public_url, &facts, &note, &text);
        let reply_to = Some(reporter.as_str()).filter(|r| r.parse::<lettre::Address>().is_ok());
        match st.mailer.send_replying(support, message, reply_to).await {
            Ok(()) => {
                sqlx::query("UPDATE content_reports SET mailed_at = now() WHERE id = $1")
                    .bind(id)
                    .execute(&st.pg)
                    .await?;
                crate::mail_count::record(&st.pg, Some(workspace), crate::mail_count::Kind::Report)
                    .await;
                sent += 1;
            }
            Err(e) => tracing::warn!(error = %e, report = %id, "a report could not be mailed"),
        }
    }
    Ok(sent)
}
