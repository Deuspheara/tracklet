//! Bootstrap snapshots in object storage (S3/MinIO-compatible) and log compaction.
//!
//! A snapshot is written per (workspace, sync group) at a sync_id. Clients download the
//! snapshots of their groups in parallel through presigned URLs, then catch up on deltas
//! from the smallest snapshot sync_id (per-group floors skip what each snapshot already has).
mod store;

use crate::{
    error::*,
    state::*,
    sync_http::{WsParam, client_schema},
};
use axum::{
    Json,
    extract::{Query, State},
};
use model::*;
use object_store::{
    ObjectStoreExt,
    aws::{AmazonS3, AmazonS3Builder},
    path::Path as OPath,
    signer::Signer,
};
use protocol::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

pub struct Blobs {
    pub s3: Store,
    /// Per workspace, what this process last wrote: the sync_id and when (ms).
    written: Mutex<HashMap<Uuid, (i64, i64)>>,
}

/// An unchanged workspace is still written again after this long.
const REFRESH_MS: i64 = 86_400_000;

/// The object store: operations go to the internal endpoint (`Deref`), presigned URLs name the
/// address clients reach it at (`Signer`).
pub struct Store {
    internal: AmazonS3,
    public: AmazonS3,
}

impl std::ops::Deref for Store {
    type Target = AmazonS3;
    fn deref(&self) -> &AmazonS3 {
        &self.internal
    }
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.internal.fmt(f)
    }
}

#[async_trait::async_trait]
impl Signer for Store {
    async fn signed_url(
        &self,
        method: axum::http::Method,
        path: &OPath,
        expires_in: Duration,
    ) -> object_store::Result<url::Url> {
        self.public.signed_url(method, path, expires_in).await
    }
}

impl Blobs {
    /// `public_endpoint`: where presigned URLs point, when clients use another address.
    pub fn new(
        cfg: &crate::config::S3Config,
        public_endpoint: Option<&str>,
    ) -> Result<Blobs, object_store::Error> {
        let client = |endpoint: &str| {
            AmazonS3Builder::new()
                .with_endpoint(endpoint)
                .with_access_key_id(&cfg.access_key)
                .with_secret_access_key(&cfg.secret_key)
                .with_bucket_name(&cfg.bucket)
                .with_region("us-east-1")
                .with_allow_http(true)
                .with_virtual_hosted_style_request(false)
                .build()
        };
        let public = public_endpoint.unwrap_or(&cfg.endpoint);
        Ok(Blobs {
            s3: Store {
                internal: client(&cfg.endpoint)?,
                public: client(public)?,
            },
            written: Mutex::default(),
        })
    }
    pub async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), object_store::Error> {
        self.s3
            .put(&OPath::from(key), bytes.into())
            .await
            .map(|_| ())
    }
    pub async fn presign(&self, key: &str) -> Result<String, object_store::Error> {
        Ok(self
            .s3
            .signed_url(
                axum::http::Method::GET,
                &OPath::from(key),
                Duration::from_secs(900),
            )
            .await?
            .to_string())
    }
}

/// All groups that exist in a workspace (workspace, teams, users, roles).
pub async fn workspace_groups(
    st: &AppState,
    ws: Uuid,
) -> Result<Vec<Uuid>, sync_server::StoreError> {
    let mut groups = vec![ws];
    // Teams and users are enumerated from the log-independent entity table.
    let found = store::teams_and_users(&st.pg, ws)
        .await
        .map_err(|e| sync_server::StoreError::Other(e.to_string()))?;
    groups.extend(found);
    for role in ROLE_GUEST..=ROLE_OWNER {
        groups.push(role_group(ws, role));
    }
    Ok(groups)
}

/// Write fresh per-group snapshots for a workspace. Returns the number of snapshots written.
pub async fn write_snapshots(st: &AppState, ws: Uuid) -> Result<usize, ApiError> {
    use sync_server::Store;
    let Some(blobs) = &st.blobs else { return Ok(0) };
    let mut n = 0;
    for g in workspace_groups(st, ws).await? {
        let (sync_id, rows) = st.store.snapshot(ws, &[g]).await?;
        let mut out = Vec::new();
        let total = rows.len() as u64;
        for chunk in rows.chunks(500) {
            let f = st
                .engine
                .codec
                .encode(&BootstrapFrame::Rows(chunk.to_vec()))
                .map_err(ApiError::internal)?;
            write_length_prefixed(&mut out, &f);
        }
        let meta = BootstrapFrame::Meta {
            sync_id,
            groups: vec![g],
            counts: vec![],
            total,
        };
        write_length_prefixed(
            &mut out,
            &st.engine.codec.encode(&meta).map_err(ApiError::internal)?,
        );
        let key = format!("snapshots/{ws}/{g}/{sync_id}.bin");
        blobs.put(&key, out).await.map_err(ApiError::internal)?;
        let written = store::Written {
            workspace: ws,
            group: g,
            sync_id,
            key: &key,
            rows: total as i64,
        };
        store::note(&st.pg, written).await?;
        n += 1;
    }
    Ok(n)
}

/// Snapshot, unless this process wrote the workspace as it is now and the files are recent. A
/// restarted server writes them anew: a new version may encode them differently.
async fn refresh_snapshots(st: &AppState, ws: Uuid) -> Result<(), ApiError> {
    use sync_server::Store;
    let Some(blobs) = &st.blobs else {
        return Ok(());
    };
    let at = st.store.last_sync_id(ws).await?;
    let now = st.engine.clock.now_ms();
    let last = blobs.written.lock().ok().and_then(|w| w.get(&ws).copied());
    if let Some((sync_id, when)) = last
        && sync_id == at
        && now - when < REFRESH_MS
        // Still noted: restoring a workspace forgets its snapshots.
        && store::newest(&st.pg, ws, ws).await?.is_some_and(|n| n.sync_id == at)
    {
        return Ok(());
    }
    write_snapshots(st, ws).await?;
    if let Ok(mut written) = blobs.written.lock() {
        written.insert(ws, (at, now));
    }
    Ok(())
}

/// Snapshot, then drop log entries older than the retention window. Snapshots are always
/// written first so a client past `min_retained_sync_id` can re-bootstrap.
pub async fn compact(st: &AppState, ws: Uuid) -> Result<u64, ApiError> {
    use sync_server::Store;
    refresh_snapshots(st, ws).await?;
    let cutoff = st.engine.clock.now_ms() - st.cfg.retention_days * 86_400_000;
    let upto = store::last_before(&st.pg, ws, cutoff).await?;
    if upto == 0 {
        return Ok(0);
    }
    Ok(st.store.compact(ws, upto).await?)
}

/// `GET /sync/snapshots`: presigned URLs for the newest snapshot of each of the caller's groups.
pub async fn manifest(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<WsParam>,
) -> ApiResult<Json<serde_json::Value>> {
    // The stored files hold every model: an older client takes the streaming bootstrap, which
    // is filtered for it.
    if client_schema(q.schema)? != ClientSchema::CURRENT {
        return Err(ApiError::not_found(
            "no snapshots for this schema: use the streaming bootstrap",
        ));
    }
    let ctx = st.ctx_for_read(&a, q.workspace).await?;
    let p = st.engine.principal(&ctx).await?;
    let blobs = st
        .blobs
        .clone()
        .ok_or_else(|| ApiError::not_found("snapshots are not configured"))?;
    let mut groups = vec![];
    let mut missing: Vec<Uuid> = vec![];
    for g in &p.groups {
        let r = store::newest(&st.pg, q.workspace, *g).await?;
        if let Some(r) = r {
            let url = blobs
                .presign(&r.object_key)
                .await
                .map_err(ApiError::internal)?;
            groups.push(
                serde_json::json!({ "group": g, "sync_id": r.sync_id, "url": url, "rows": r.rows }),
            );
        } else {
            missing.push(*g);
        }
    }
    Ok(Json(
        serde_json::json!({ "groups": groups, "all_groups": p.groups, "missing": missing }),
    ))
}

pub fn blobs_from(cfg: &crate::config::Config) -> Option<Arc<Blobs>> {
    cfg.s3
        .as_ref()
        .and_then(|c| Blobs::new(c, cfg.s3_public_endpoint.as_deref()).ok())
        .map(Arc::new)
}
