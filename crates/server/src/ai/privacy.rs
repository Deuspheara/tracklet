//! What a person is shown of what agents did for others: an admin sees everyone's actions, but
//! an issue stays readable by those who may read it, here as everywhere else.
//!
//! Owns: `Viewer`, `HIDDEN`.
//! Not allowed: showing words about an issue the viewer could not open.
use crate::{error::ApiResult, state::AppState};
use model::ModelKind;
use serde_json::Value as J;
use std::collections::HashMap;
use sync_server::{AuthCtx, Principal, Store, authz};
use uuid::Uuid;

/// What stands where words are held back.
pub const HIDDEN: &str = "Hidden: it is about an issue you cannot see";

pub struct Viewer<'a> {
    st: &'a AppState,
    principal: Principal,
    /// Issues already looked at.
    known: HashMap<Uuid, bool>,
}

impl<'a> Viewer<'a> {
    pub async fn new(st: &'a AppState, ctx: &AuthCtx) -> ApiResult<Self> {
        Ok(Self {
            principal: st.engine.principal(ctx).await?,
            st,
            known: HashMap::new(),
        })
    }

    /// Whether every issue a call's preview names is one the viewer can read. An issue that is
    /// gone is not.
    pub async fn sees(&mut self, preview: Option<&J>) -> ApiResult<bool> {
        let targets = preview.and_then(|p| p["targets"].as_array());
        // What read or changed the workspace at large may repeat anything its person can see.
        if targets
            .into_iter()
            .flatten()
            .any(|t| t["kind"] == "workspace")
        {
            return Ok(false);
        }
        self.reads_issues(preview).await
    }

    /// Whether every issue a call's preview names is one the viewer can read, whatever else
    /// it touches.
    pub async fn reads_issues(&mut self, preview: Option<&J>) -> ApiResult<bool> {
        let targets = preview.and_then(|p| p["targets"].as_array());
        let issues = targets
            .into_iter()
            .flatten()
            .filter(|t| t["kind"] == "issue");
        for target in issues {
            let Some(id) = target["id"].as_str().and_then(|s| s.parse().ok()) else {
                return Ok(false);
            };
            let seen = match self.known.get(&id) {
                Some(seen) => *seen,
                None => {
                    let ws = self.principal.workspace_id;
                    let row = self.st.store.get(ws, ModelKind::Issue, id).await?;
                    let seen = row.is_some_and(|r| authz::can_read(&self.principal, &r.groups));
                    self.known.insert(id, seen);
                    seen
                }
            };
            if !seen {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the viewer can read everything the run read or changed: what it said may repeat
    /// any of it.
    pub async fn sees_run(&mut self, run: Uuid) -> ApiResult<bool> {
        // The run and the runs of its chat before it: the model is given all of them.
        let previews = sqlx::query_scalar!(
            "SELECT c.preview FROM ai_tool_calls c
             JOIN ai_runs r ON r.id = c.run_id
             JOIN ai_runs this ON this.id = $1
             WHERE coalesce(r.chat, r.id) = coalesce(this.chat, this.id)
               AND (r.created_at, r.id) <= (this.created_at, this.id)",
            run
        )
        .fetch_all(&self.st.pg)
        .await?;
        for preview in previews {
            if !self.sees(preview.as_ref()).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
