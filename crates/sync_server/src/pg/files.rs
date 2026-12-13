//! What a change to an `Attachment` row means for the stored file it names, in the transaction
//! that changes the row.
//!
//! Owns: `storage_files.unlisted_at` as rows come and go. The server counts the quota from it and
//! erases what stayed unlisted (`server::billing::files`).
//! Not allowed: deleting a row of `storage_files`, or touching object storage.
use crate::store::StoreResult;
use model::{ModelKind, Row};
use sqlx::PgConnection;
use uuid::Uuid;

/// `row` was written: the file it names is attached.
pub(super) async fn written(tx: &mut PgConnection, ws: Uuid, row: &Row) -> StoreResult<()> {
    if row.model == ModelKind::Attachment {
        sqlx::query(
            "UPDATE storage_files SET unlisted_at = NULL
             WHERE s3_key = $1 AND workspace_id = $2 AND unlisted_at IS NOT NULL",
        )
        .bind(row.str("s3_key"))
        .bind(ws)
        .execute(tx)
        .await?;
    }
    Ok(())
}

/// `row` is about to be removed: the file it names is no longer attached.
pub(super) async fn removed(tx: &mut PgConnection, ws: Uuid, row: &Row) -> StoreResult<()> {
    sqlx::query(
        "UPDATE storage_files SET unlisted_at = now()
         WHERE s3_key = $1 AND workspace_id = $2 AND unlisted_at IS NULL",
    )
    .bind(row.str("s3_key"))
    .bind(ws)
    .execute(tx)
    .await?;
    Ok(())
}
