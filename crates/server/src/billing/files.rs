//! The stored files nothing is attached to any more. They stopped counting against the quota
//! (`sync_server`'s `pg::files` marks them as rows go), and are erased here a day later, so that
//! a deletion can be undone until then. Only where something is limited: with `BILLING` off, no
//! file is erased.
//!
//! Owns: `erase_unlisted`, `room_to_hold`. Not allowed: erasing a file a row still names.
use crate::state::AppState;
use model::ModelKind;
use object_store::{ObjectStoreExt, path::Path as OPath};
use sqlx::PgConnection;
use uuid::Uuid;

/// How long an unattached file is kept, and how long an upload has to be attached.
const KEPT: &str = "1 day";
/// How many files one pass erases in a workspace.
const PASS: i64 = 500;

/// Whether `account` may hold `size` more bytes, files waiting to be erased included: they may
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
/// erase what has been unattached for a day. The number of files erased.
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
    let listed = listed(st, ws).await?;
    sqlx::query(
        "UPDATE storage_files
         SET unlisted_at = CASE WHEN s3_key = ANY($2) THEN NULL ELSE now() END
         WHERE workspace_id = $1
           AND ((s3_key = ANY($2) AND unlisted_at IS NOT NULL)
                OR (NOT s3_key = ANY($2) AND unlisted_at IS NULL
                    AND created_at < now() - $3::interval))",
    )
    .bind(ws)
    .bind(&listed)
    .bind(KEPT)
    .execute(&st.pg)
    .await?;
    let due: Vec<String> = sqlx::query_scalar(
        "SELECT s3_key FROM storage_files
         WHERE workspace_id = $1 AND unlisted_at < now() - $2::interval LIMIT $3",
    )
    .bind(ws)
    .bind(KEPT)
    .bind(PASS)
    .fetch_all(&st.pg)
    .await?;
    let mut erased = 0;
    for key in due {
        match blobs.s3.delete(&OPath::from(key.as_str())).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
            Err(e) => return Err(e.into()),
        }
        erased += sqlx::query("DELETE FROM storage_files WHERE s3_key = $1")
            .bind(&key)
            .execute(&st.pg)
            .await?
            .rows_affected();
    }
    Ok(erased)
}
