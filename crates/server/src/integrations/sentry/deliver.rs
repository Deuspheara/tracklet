//! Tracklet to Sentry: resolve or reopen the linked Sentry issues to match an issue's status.
//!
//! Owns: `deliver` (one outgoing row of kind `sentry` per connection).
//! Must not: call Sentry without a bounded timeout.
use super::apply::state_kind;
use super::issue_link::{Shown, write_link};
use super::request::Installed;
use super::*;

/// One queued status change of a Tracklet issue, told to the Sentry issues linked to it: resolved
/// when it is done, unresolved when it is open again and Sentry has it resolved.
pub(crate) async fn deliver(
    st: &AppState,
    ws: Uuid,
    connection: Option<Uuid>,
    body: &Value,
) -> Result<u16, String> {
    let sentry = st
        .integrations
        .sentry
        .clone()
        .ok_or("this server has no Sentry integration")?;
    let connection = connection.ok_or("no connection")?;
    let issue = body["issue"]
        .as_str()
        .and_then(|i| Uuid::parse_str(i).ok())
        .ok_or("no issue")?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT account, external_id FROM connections
         WHERE id = $1 AND workspace_id = $2 AND provider = 'sentry' AND revoked_at IS NULL",
    )
    .bind(connection)
    .bind(ws)
    .fetch_optional(&st.pg)
    .await
    .map_err(|_| "the database did not answer".to_string())?;
    let (org, external) = row.ok_or("Sentry is no longer connected")?;
    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT sentry_issue, project FROM sentry_issue_links
         WHERE connection_id = $1 AND issue_id = $2",
    )
    .bind(connection)
    .bind(issue)
    .fetch_all(&st.pg)
    .await
    .map_err(|_| "the database did not answer".to_string())?;
    if linked.is_empty() {
        return Ok(204);
    }
    let Ok(Some(row)) = st.store.get(ws, ModelKind::Issue, issue).await else {
        return Ok(204);
    };
    let Some(kind) = state_kind(st, ws, &row).await else {
        return Ok(204);
    };
    let team = row.id_field("team_id").ok_or("no team")?;
    let at = Installed {
        id: connection,
        ws,
        org,
        external,
        by: Uuid::nil(),
    };
    let c = at.reference();
    let failed = |e: ConnectorError| match e {
        ConnectorError::Revoked => "Sentry refused the installation's token".to_string(),
        ConnectorError::RateLimited(_) => "Sentry asked to wait".to_string(),
        _ => "Sentry did not take it".to_string(),
    };
    for (sentry_issue, project) in linked {
        let now = match sentry.issue(&c, &sentry_issue).await {
            Ok(i) => i,
            Err(ConnectorError::NotFound) => continue,
            Err(e) => return Err(failed(e)),
        };
        let want = match (kind, now.status.as_str()) {
            (STATE_DONE, s) if s != "resolved" => Some("resolved"),
            (k, "resolved") if k != STATE_DONE && k != STATE_CANCELED => Some("unresolved"),
            _ => None,
        };
        let Some(want) = want else { continue };
        sentry
            .set_status(&c, &sentry_issue, want)
            .await
            .map_err(failed)?;
        let _ = sqlx::query(
            "UPDATE sentry_issue_links SET told = $3, told_at = now()
             WHERE connection_id = $1 AND sentry_issue = $2",
        )
        .bind(connection)
        .bind(&sentry_issue)
        .bind(want)
        .execute(&st.pg)
        .await;
        let shown = Shown {
            short_id: now.short_id.clone(),
            title: now.title.clone(),
            resolved: want == "resolved",
        };
        if let Err(e) = write_link(
            st,
            &sentry,
            &at,
            &sentry_issue,
            &project,
            team,
            issue,
            &shown,
        )
        .await
        {
            tracing::warn!(%ws, error = %e, "the Sentry link was not brought up to date");
        }
    }
    Ok(200)
}
