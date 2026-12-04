//! Adding and taking off an issue's labels through `/api/v1` (`add_labels`, `remove_labels`):
//! merged with the labels the issue has when the write is made, not when the request was read,
//! so that two writers changing different labels of one issue at once both keep theirs.
//! Entry points: `LabelEdit`, and the per-issue lock it holds until the write is done (`Held`).
use crate::api::View;
use crate::api_projects::resolve_labels;
use crate::{error::*, state::AppState};
use axum::http::StatusCode;
use model::*;
use std::time::Duration;
use sync_server::Store;
use uuid::Uuid;

/// How long a merge waits for another one on the same issue before giving up.
const WAIT: Duration = Duration::from_secs(10);

/// Labels to add to and take off one issue, resolved in its team.
pub(crate) struct LabelEdit {
    add: Vec<Uuid>,
    remove: Vec<Uuid>,
}

impl LabelEdit {
    /// None when neither list is given. A label in both is refused: which one wins is a guess.
    pub(crate) fn new(
        v: &View,
        team: Uuid,
        add: Option<&[String]>,
        remove: Option<&[String]>,
    ) -> ApiResult<Option<Self>> {
        if add.is_none() && remove.is_none() {
            return Ok(None);
        }
        let add = resolve_labels(v, team, add.unwrap_or_default())?;
        let remove = resolve_labels(v, team, remove.unwrap_or_default())?;
        if let Some(both) = add.iter().find(|l| remove.contains(l)) {
            let name = v
                .get(ModelKind::Label, *both)
                .map_or_else(|| both.to_string(), |l| l.str("name").to_string());
            return Err(ApiError::bad(format!(
                "the label {name} is both added and removed"
            )));
        }
        Ok(Some(Self { add, remove }))
    }

    /// Takes the issue's label lock, then sets `label_ids` in `f`: the list `f` already replaces
    /// them with (`labels`, `label_ids`), else the issue's labels as stored now, with `add` added
    /// and `remove` taken off. The lock is to be released once the write is done.
    pub(crate) async fn apply(
        self,
        st: &AppState,
        ctx: &sync_server::AuthCtx,
        issue: Uuid,
        f: &mut Fields,
    ) -> ApiResult<Held> {
        let held = Held::take(st, &[issue]).await?;
        let stored = match f.get("label_ids") {
            Some(Value::Ids(_)) => None,
            _ => Some(
                st.store
                    .get(ctx.workspace_id, ModelKind::Issue, issue)
                    .await?
                    .ok_or_else(|| ApiError::not_found("issue not found"))?,
            ),
        };
        self.merge(stored.as_ref(), f);
        Ok(held)
    }

    /// Sets `label_ids` in `f`: the list `f` already replaces them with, else `stored`'s, with
    /// `add` added and `remove` taken off. The caller holds the issue's lock (`Held::take`), or
    /// writes nothing (a dry run).
    pub(crate) fn merge(&self, stored: Option<&Row>, f: &mut Fields) {
        let mut ids: Vec<Uuid> = match f.get("label_ids") {
            Some(Value::Ids(ids)) => ids.clone(),
            _ => stored
                .map(|r| r.ids("label_ids").to_vec())
                .unwrap_or_default(),
        };
        for label in &self.add {
            if !ids.contains(label) {
                ids.push(*label);
            }
        }
        ids.retain(|l| !self.remove.contains(l));
        f.insert("label_ids".into(), Value::Ids(ids));
    }
}

/// The lock on one issue's labels, on every replica: a transaction-level advisory lock, so that
/// a request that fails or is dropped lets it go with its connection.
pub(crate) struct Held(sqlx::Transaction<'static, sqlx::Postgres>);

impl Held {
    /// The locks of all of `issues`, on one connection: all of them or none, so that two bulk
    /// writes never each hold a part of the other's. Polls rather than waits in Postgres: a
    /// waiting request holds no connection that the holder's own write may need.
    pub(crate) async fn take(st: &AppState, issues: &[Uuid]) -> ApiResult<Self> {
        let keys: Vec<String> = issues.iter().map(|i| format!("issue-labels:{i}")).collect();
        let deadline = tokio::time::Instant::now() + WAIT;
        loop {
            let mut tx = st.pg.begin().await?;
            let mut free = true;
            for key in &keys {
                free =
                    sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(hashtextextended($1, 0))")
                        .bind(key)
                        .fetch_one(&mut *tx)
                        .await?;
                if !free {
                    break;
                }
            }
            if free {
                return Ok(Self(tx));
            }
            // Lets go of the locks taken so far.
            tx.rollback().await?;
            if tokio::time::Instant::now() >= deadline {
                return Err(ApiError(
                    StatusCode::CONFLICT,
                    "the issue's labels are being changed by another request: try again".into(),
                ));
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub(crate) async fn release(self) -> ApiResult<()> {
        self.0.commit().await?;
        Ok(())
    }
}
