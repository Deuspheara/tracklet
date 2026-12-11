//! Sentry to Tracklet: a delivery says "look at this Sentry issue"; its status is read from Sentry.
//!
//! Owns: `apply`, `connected` (the first read after a connection).
//! Must not: take a status from the delivery itself.
use super::issue_link::{Shown, write_link};
use super::request::Installed;
use super::*;

/// After a Sentry installation is kept: the row that tells Sentry of statuses, seen with the
/// eyes of the admin who connected.
pub async fn connected(st: &AppState, ws: Uuid, connection: Uuid, admin: Uuid) -> sqlx::Result<()> {
    let cursor = st.store.last_sync_id(ws).await.unwrap_or(0);
    sqlx::query("DELETE FROM webhooks WHERE connection_id = $1 AND kind = 'sentry'")
        .bind(connection)
        .execute(&st.pg)
        .await?;
    sqlx::query(
        "INSERT INTO webhooks
             (id, workspace_id, url, events, secret_salt, created_by, created_at, cursor, kind,
              actions, changed, connection_id)
         VALUES ($1, $2, '', '{issue}', '', $3, $4, $5, 'sentry', '{create,update}', '{state_id}',
                 $6)",
    )
    .bind(Uuid::now_v7())
    .bind(ws)
    .bind(admin)
    .bind(st.engine.clock.now_ms())
    .bind(cursor)
    .bind(connection)
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// The kind of the workflow state an issue is in.
pub(super) async fn state_kind(st: &AppState, ws: Uuid, issue: &model::Row) -> Option<i64> {
    let state = st
        .store
        .get(ws, ModelKind::WorkflowState, issue.id_field("state_id")?)
        .await
        .ok()??;
    Some(state.int("kind"))
}

/// The first state of `kind` of `team`, by position.
pub(super) async fn first_state(st: &AppState, ws: Uuid, team: Uuid, kind: i64) -> Option<Uuid> {
    let states = st
        .store
        .by_index(ws, ModelKind::WorkflowState, "team_id", team)
        .await
        .ok()?;
    states
        .iter()
        .filter(|s| s.int("kind") == kind)
        .min_by(|a, b| a.str("position").cmp(b.str("position")))
        .map(|s| s.id)
}

/// A Sentry delivery of connection `connection`: the Sentry issue it names is read again, and the
/// Tracklet issue made from it follows its status. Answers whether anything was written.
pub async fn apply(st: &AppState, connection: Uuid, body: &[u8]) -> anyhow::Result<bool> {
    let Some(sentry) = st.integrations.sentry.clone() else {
        anyhow::bail!("this server has no Sentry integration");
    };
    let v: Value = serde_json::from_slice(body)?;
    let issue = match &v["data"]["issue"]["id"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return Ok(false),
    };
    if !is_issue_id(&issue) {
        return Ok(false);
    }
    let row: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT workspace_id, account, external_id FROM connections
         WHERE id = $1 AND provider = 'sentry' AND revoked_at IS NULL",
    )
    .bind(connection)
    .fetch_optional(&st.pg)
    .await?;
    let Some((ws, org, external)) = row else {
        return Ok(false);
    };
    let linked: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sentry_issue_links
                        WHERE connection_id = $1 AND sentry_issue = $2)",
    )
    .bind(connection)
    .bind(&issue)
    .fetch_one(&st.pg)
    .await?;
    if !linked {
        return Ok(false);
    }
    let at = Installed {
        id: connection,
        ws,
        org,
        external,
        by: Uuid::nil(),
    };
    // Sentry's word now, never the delivery's.
    let seen = sentry.issue(&at.reference(), &issue).await?;
    let links: Vec<(Uuid, String, bool, bool)> = sqlx::query_as(
        "SELECT issue_id, project, created,
                COALESCE(told_at > now() - interval '10 minutes', false) AND told IS NOT NULL
                    AND told = $3
         FROM sentry_issue_links
         WHERE connection_id = $1 AND sentry_issue = $2",
    )
    .bind(connection)
    .bind(&issue)
    .bind(&seen.status)
    .fetch_all(&st.pg)
    .await?;
    let mut wrote = false;
    for (id, project, created, echo) in links {
        let Ok(Some(row)) = st.store.get(ws, ModelKind::Issue, id).await else {
            continue;
        };
        let Some(team) = row.id_field("team_id") else {
            continue;
        };
        let shown = Shown {
            short_id: seen.short_id.clone(),
            title: seen.title.clone(),
            resolved: seen.status == "resolved",
        };
        write_link(st, &sentry, &at, &issue, &project, team, id, &shown).await?;
        // Only an issue made from Sentry follows Sentry's status (ADR 0032, review H1), and not
        // when Sentry only says back what Tracklet just told it.
        if !created || echo {
            continue;
        }
        let kind = state_kind(st, ws, &row).await;
        let target = match (seen.status.as_str(), kind) {
            ("resolved", Some(k)) if k != STATE_DONE && k != STATE_CANCELED => {
                first_state(st, ws, team, STATE_DONE).await
            }
            ("unresolved", Some(STATE_DONE)) => first_state(st, ws, team, STATE_TODO).await,
            _ => None,
        };
        if let Some(state) = target {
            let mut fields = Fields::new();
            fields.insert("state_id".into(), model::Value::Id(state));
            mutate(
                st,
                ws,
                vec![Op::Update {
                    model: ModelKind::Issue,
                    id,
                    fields,
                }],
            )
            .await?;
            // Tracklet now follows Sentry: what it told Sentry before is no echo any more.
            sqlx::query(
                "UPDATE sentry_issue_links SET told = NULL, told_at = NULL
                 WHERE connection_id = $1 AND sentry_issue = $2",
            )
            .bind(connection)
            .bind(&issue)
            .execute(&st.pg)
            .await?;
            wrote = true;
        }
    }
    Ok(wrote)
}
