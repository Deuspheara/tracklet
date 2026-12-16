//! Who was behind a change the journal shows (TRK-442): an agent's call, an API key or a
//! connected app. Kept as long as the row, unlike `change_origins`; no row means the person made
//! it in their own session.
//!
//! Owns: `of_write`, `of_call`, `of_rows`. Table: `change_authors`.
//! Not allowed: deciding what anyone may see.
use crate::state::AppState;
use std::collections::HashMap;
use uuid::Uuid;

/// Who was behind one row.
pub struct Author {
    /// The name of the key or app; `None` for the built-in assistant.
    pub via: Option<String>,
    /// Its call, when it went through the gate.
    pub call: Option<Uuid>,
    /// It came through a connected app.
    pub app: bool,
}

/// Note the issues, comments and history that transaction `tx`, ending at `sync_id`, wrote with
/// API token `token`.
pub async fn of_write(
    st: &AppState,
    ws: Uuid,
    tx: Uuid,
    sync_id: i64,
    token: Uuid,
) -> sqlx::Result<()> {
    // The window bounds the scan of the log by its key; no transaction is longer.
    sqlx::query(
        "INSERT INTO change_authors (workspace_id, row_id, call_id, token_id, grant_id)
         SELECT s.workspace_id, s.model_id, t.call_id,
                CASE WHEN t.grant_id IS NULL THEN
                    coalesce(t.origin_token, CASE WHEN t.kind <> 'run' THEN t.id END)
                END,
                t.grant_id
         FROM sync_actions s CROSS JOIN api_tokens t
         WHERE t.id = $4 AND s.workspace_id = $1 AND s.sync_id > $2 - 100000 AND s.sync_id <= $2
           AND s.tx_id = $3 AND s.action = 0
           AND s.model IN ('issue', 'comment', 'issue_history')
         ON CONFLICT DO NOTHING",
    )
    .bind(ws)
    .bind(sync_id)
    .bind(tx)
    .bind(token)
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// Note a row that agent call `call` wrote itself, past the public API.
pub async fn of_call(st: &AppState, ws: Uuid, row: Uuid, call: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO change_authors (workspace_id, row_id, call_id) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(ws)
    .bind(row)
    .bind(call)
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// Who was behind those of `rows` that no person made in their own session; all of the
/// workspace's when `rows` is `None`.
pub async fn of_rows(
    st: &AppState,
    ws: Uuid,
    rows: Option<&[Uuid]>,
) -> sqlx::Result<HashMap<Uuid, Author>> {
    let found: Vec<(Uuid, Option<String>, Option<Uuid>, bool)> = sqlx::query_as(
        "SELECT a.row_id, coalesce(o.name, k.name), a.call_id,
                coalesce(a.grant_id, c.grant_id) IS NOT NULL
         FROM change_authors a
         LEFT JOIN ai_tool_calls c ON c.id = a.call_id
         LEFT JOIN oauth_grants g ON g.id = coalesce(a.grant_id, c.grant_id)
         LEFT JOIN oauth_clients o ON o.client_id = g.client_id
         LEFT JOIN api_tokens k ON k.id = coalesce(a.token_id, c.token_id) AND k.kind <> 'session'
         WHERE a.workspace_id = $1 AND ($2::uuid[] IS NULL OR a.row_id = ANY($2))",
    )
    .bind(ws)
    .bind(rows)
    .fetch_all(&st.pg)
    .await?;
    Ok(found
        .into_iter()
        .map(|(row, via, call, app)| (row, Author { via, call, app }))
        .collect())
}
