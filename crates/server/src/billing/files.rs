//! The stored files nothing is attached to any more. They stop counting against the quota.
//! One whose attachment was deleted (`sync_server`'s `pg::files` notes when) is erased here a
//! month later, so that the deletion can be undone until then. An upload never attached is kept:
//! a client that was offline may still attach it. Only where something is limited: with `BILLING`
//! off, no file is erased.
//!
//! Owns: `erase_unlisted`, `room_to_hold`. Not allowed: erasing a file a row still names, or one
//! that no deleted row named.
use crate::{snapshots::Blobs, state::AppState};
use model::ModelKind;
use object_store::{ObjectStoreExt, path::Path as OPath};
use sqlx::PgConnection;
use uuid::Uuid;

/// How long an upload has to be attached before it stops counting.
const COUNTED: &str = "1 day";
/// How long a file is kept after the row that named it was deleted.
const KEPT: &str = "30 days";
/// How many files one pass erases in a workspace.
const PASS: i64 = 500;

/// Whether `account` may hold `size` more bytes, files no longer counted included: they may
/// take as much room as the quota, so that deleting and uploading in turn stores no more.
pub(super) async fn room_to_hold(
    tx: &mut PgConnection,
    account: Uuid,
    size: i64,
    limit: i64,
) -> sqlx::Result<bool> {
    let held: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(size), 0)::bigint FROM storage_files WHERE account_id = $1",
    )
    .bind(account)
    .fetch_one(tx)
    .await?;
    Ok(held.saturating_add(size) <= limit.saturating_mul(2))
}

/// The files the `Attachment` rows of `ws` name.
async fn listed(st: &AppState, ws: Uuid) -> anyhow::Result<Vec<String>> {
    let ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM entities WHERE workspace_id = $1 AND model = $2")
            .bind(ws)
            .bind(ModelKind::Attachment.name())
            .fetch_all(&st.pg)
            .await?;
    let keys: Vec<_> = ids
        .into_iter()
        .map(|id| (ModelKind::Attachment, id))
        .collect();
    let rows = st.store.rows(ws, &keys).await?;
    Ok(rows.iter().map(|r| r.str("s3_key").to_string()).collect())
}

/// Set the marks of `ws` right by its rows (an upload never attached, two rows of one file), then
/// erase what has been deleted for a month. The number of files erased.
pub async fn erase_unlisted(st: &AppState, ws: Uuid) -> anyhow::Result<u64> {
    let (Some(_), Some(blobs)) = (st.cfg.billing.provider(), &st.blobs) else {
        return Ok(0);
    };
    let stored: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM storage_files WHERE workspace_id = $1)")
            .bind(ws)
            .fetch_one(&st.pg)
            .await?;
    if !stored {
        return Ok(0);
    }
    let named = listed(st, ws).await?;
    sqlx::query(
        "UPDATE storage_files SET unlisted_at = NULL, removed_at = NULL
         WHERE workspace_id = $1 AND s3_key = ANY($2)
           AND (unlisted_at IS NOT NULL OR removed_at IS NOT NULL)",
    )
    .bind(ws)
    .bind(&named)
    .execute(&st.pg)
    .await?;
    sqlx::query(
        "UPDATE storage_files SET unlisted_at = now()
         WHERE workspace_id = $1 AND NOT s3_key = ANY($2) AND unlisted_at IS NULL
           AND created_at < now() - $3::interval",
    )
    .bind(ws)
    .bind(&named)
    .bind(COUNTED)
    .execute(&st.pg)
    .await?;
    let due: Vec<String> = sqlx::query_scalar(
        "SELECT s3_key FROM storage_files
         WHERE workspace_id = $1 AND removed_at < now() - $2::interval LIMIT $3",
    )
    .bind(ws)
    .bind(KEPT)
    .bind(PASS)
    .fetch_all(&st.pg)
    .await?;
    let mut erased = 0;
    for key in due {
        erased += erase(st, blobs, ws, &key).await?;
    }
    Ok(erased)
}

/// Erase one file, if it is still due and no row names it. Its `storage_files` row stays locked
/// meanwhile, so that a row written for it now waits.
async fn erase(st: &AppState, blobs: &Blobs, ws: Uuid, key: &str) -> anyhow::Result<u64> {
    let mut tx = st.pg.begin().await?;
    let due: Option<String> = sqlx::query_scalar(
        "SELECT s3_key FROM storage_files
         WHERE s3_key = $1 AND removed_at < now() - $2::interval FOR UPDATE",
    )
    .bind(key)
    .bind(KEPT)
    .fetch_optional(&mut *tx)
    .await?;
    if due.is_none() || listed(st, ws).await?.iter().any(|named| named == key) {
        return Ok(0);
    }
    match blobs.s3.delete(&OPath::from(key)).await {
        Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
        Err(e) => return Err(e.into()),
    }
    let gone = sqlx::query("DELETE FROM storage_files WHERE s3_key = $1")
        .bind(key)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(gone)
}
