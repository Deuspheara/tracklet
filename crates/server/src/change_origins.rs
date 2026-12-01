//! Which key or connected app sent a change (ADR 0027): a server-only record beside the change
//! log, so a subscription can skip the changes its own app made and Connected apps can say what
//! an app did. Nothing synced carries it.
//!
//! Owns: `record`, `settle`, `of_transactions`, `prune`. Table: `change_origins`.
//! Invariant: recorded before the change is sent, so a committed change of the public API always
//! has its row (a refused one leaves a row nobody reads).
use crate::state::AppState;
use std::collections::HashMap;
use uuid::Uuid;

/// How long origins are kept: longer than any webhook stays behind the log.
const KEPT_DAYS: i32 = 30;

/// Where a change came from, as far as subscriptions care.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    Grant(Uuid),
    Key(Uuid),
}

/// Record that transaction `tx` of `ws` is sent with API token `token`. A gate run token counts
/// as the grant or key it acts for.
pub async fn record(st: &AppState, ws: Uuid, tx: Uuid, token: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO change_origins (workspace_id, tx_id, grant_id, token_id)
         SELECT $1, $2, grant_id, CASE WHEN grant_id IS NULL THEN coalesce(origin_token, id) END
         FROM api_tokens WHERE id = $3
         ON CONFLICT DO NOTHING",
    )
    .bind(ws)
    .bind(tx)
    .bind(token)
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// Note where committed transaction `tx` ends in the log (for the activity of an app).
pub async fn settle(st: &AppState, ws: Uuid, tx: Uuid, sync_id: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE change_origins SET sync_id = $3 WHERE workspace_id = $1 AND tx_id = $2")
        .bind(ws)
        .bind(tx)
        .bind(sync_id)
        .execute(&st.pg)
        .await?;
    Ok(())
}

/// The origins of those of `txs` that have one.
pub async fn of_transactions(
    st: &AppState,
    ws: Uuid,
    txs: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Origin>> {
    if txs.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(Uuid, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT tx_id, grant_id, token_id FROM change_origins
         WHERE workspace_id = $1 AND tx_id = ANY($2)",
    )
    .bind(ws)
    .bind(txs)
    .fetch_all(&st.pg)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(tx, grant, token)| {
            let origin = grant.map(Origin::Grant).or(token.map(Origin::Key))?;
            Some((tx, origin))
        })
        .collect())
}

/// Forget old origins.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM change_origins WHERE at < now() - make_interval(days => $1)")
        .bind(KEPT_DAYS)
        .execute(pg)
        .await?;
    Ok(())
}
