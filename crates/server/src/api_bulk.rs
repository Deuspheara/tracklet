//! One change to many issues at once (TRK-206): `POST /api/v1/issues/bulk`, picked by the search
//! filters, a saved view or a list, at most `CAP` of them, with a dry run that writes nothing.
//!
//! Owns: `routes`. Entry point: `routes` (merged by `lib.rs`).
//! Each issue is checked as the caller (`Engine::check_update`) and changed exactly as
//! `updateIssue` would (`api::change_of`); the writes go in chunks of `CHUNK` issues through the
//! usual write path, so permissions and change origins apply. One refused issue fails alone.
//! Not allowed: titles and descriptions (a bulk title change is always a mistake), truncating
//! a match above the cap.
use crate::api::{
    Change, IssueFilter, Patch, View, change_of, identifier, issue_json, matching, resolve_issue,
    resolve_team, run,
};
use crate::api_doc::ErrorBody;
use crate::api_issue_fields::brief;
use crate::api_labels::{Held, LabelEdit};
use crate::{error::*, state::*};
use axum::http::StatusCode;
use axum::{Json, Router, extract::State, routing::post};
use model::*;
use protocol::Op;
use serde::Deserialize;
use serde_json::{Value as J, json};
use sync_server::{AuthCtx, EngineError, Store};
use utoipa::ToSchema;
use uuid::Uuid;

/// Most issues one call changes. More matching is refused, never cut short.
pub const CAP: usize = 100;
/// Issues written in one transaction.
const CHUNK: usize = 25;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/issues/bulk", post(bulk_update))
}

/// The `searchIssues` filters. At least one must narrow the match.
#[derive(Deserialize, Default, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = BulkFilter)]
pub struct Filter {
    /// Text in the title, the description or a comment.
    q: Option<String>,
    /// Exactly this title, ignoring case.
    title: Option<String>,
    /// Workflow state name.
    state: Option<String>,
    /// Assignee's user id.
    assignee: Option<Uuid>,
    /// An agent's id or name, "me" or "none".
    delegate: Option<String>,
    /// Team key or id.
    team: Option<String>,
    /// Project name or id, or "none".
    project: Option<String>,
    /// Label name or id.
    label: Option<String>,
    /// "current", a cycle number, name or id, or "none".
    cycle: Option<String>,
    /// Leave out done and canceled issues.
    open: Option<bool>,
}

impl Filter {
    fn is_empty(&self) -> bool {
        self.q.as_deref().is_none_or(|q| q.trim().is_empty())
            && self.title.is_none()
            && self.state.is_none()
            && self.assignee.is_none()
            && self.delegate.is_none()
            && self.team.is_none()
            && self.project.is_none()
            && self.label.is_none()
            && self.cycle.is_none()
            && self.open != Some(true)
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = BulkUpdate)]
pub struct Bulk {
    workspace: Option<Uuid>,
    /// Pick the issues as `searchIssues` does. One of `filter`, `view` and `issues`.
    filter: Option<Filter>,
    /// Pick the issues a saved view shows: its name or id.
    view: Option<String>,
    /// Pick these issues: ids or identifiers such as ENG-12.
    issues: Option<Vec<String>>,
    /// The change, as `updateIssue` takes it, without `title` and `description`.
    patch: Patch,
    /// Write nothing; answer what would change.
    #[serde(default)]
    dry_run: bool,
    /// The number of issues the dry run matched: when it is no longer that, nothing is written
    /// (409).
    expect: Option<usize>,
}

/// One issue's planned change.
struct Planned {
    row: Row,
    name: String,
    fields: Fields,
    labels: Option<LabelEdit>,
    ops: Vec<Op>,
}

/// What the call did, issue by issue.
#[derive(Default)]
struct Outcome {
    updated: Vec<String>,
    unchanged: Vec<String>,
    failed: Vec<J>,
}

impl Outcome {
    fn fail(&mut self, name: &str, error: impl ToString) {
        self.failed
            .push(json!({ "issue": name, "error": error.to_string() }));
    }
}

#[utoipa::path(
    post, path = "/api/v1/issues/bulk", operation_id = "bulkUpdateIssues", tag = "issues",
    request_body = Bulk,
    responses((status = 200, description = "What was done, issue by issue: `matched` (how many issues were picked), `updated`, `unchanged` (already as asked) and `failed` (`{issue, error}`: refused or not valid in its team, the others are still written), as identifiers. A dry run answers the same without writing, and also `issues`: each picked issue in brief, with `changes` (the fields that would change) and its `error` if it would fail; above the cap it also says `over_cap` and lists the first 100.", body = Object),
        (status = 400, description = "A missing workspace, not exactly one of `filter`, `view` and `issues`, an empty filter or change, `title` or `description` in the change, a value not understood, or more than 100 issues matched.", body = ErrorBody),
        (status = 404, description = "No such view.", body = ErrorBody),
        (status = 409, description = "`expect` was given and another number of issues matches now.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema.", body = ErrorBody))
)]
pub(crate) async fn bulk_update(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<Bulk>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = crate::api_planning::context(&st, &a, b.workspace).await?;
    if b.patch.title.is_some() || b.patch.description.is_some() {
        return Err(ApiError::bad(
            "title and description can't be changed in bulk: use updateIssue",
        ));
    }
    if b.patch.is_empty() {
        return Err(ApiError::bad("the patch changes nothing"));
    }
    let now = st.engine.clock.now_ms();
    let mut out = Outcome::default();
    let picked = pick(&st, &a, &ctx, &v, &b, now, &mut out).await?;
    let matched = picked.len() + out.failed.len();
    if let Some(expect) = b.expect
        && expect != matched
    {
        return Err(ApiError(
            StatusCode::CONFLICT,
            format!("{matched} issues match now, not {expect}: run the dry run again"),
        ));
    }
    let over = matched > CAP;
    if over && !b.dry_run {
        return Err(ApiError::bad(format!(
            "{matched} issues match, at most {CAP}: narrow the filter"
        )));
    }
    let mut planned = vec![];
    let mut shown = vec![];
    for row in picked.into_iter().take(CAP) {
        let name = identifier(&v, &row);
        let plan = plan(&st, &ctx, &v, &row, &b.patch, now).await;
        if b.dry_run {
            let mut j = brief(issue_json(&v, &row));
            match &plan {
                Ok(p) => j["changes"] = json!(would_change(&v, p)),
                Err(e) => j["error"] = json!(e),
            }
            shown.push(j);
        }
        match plan {
            Ok(p) => planned.push(Planned { name, ..p }),
            Err(e) => out.fail(&name, e),
        }
    }
    if b.dry_run {
        for p in planned {
            if would_change(&v, &p).is_empty() {
                out.unchanged.push(p.name);
            } else {
                out.updated.push(p.name);
            }
        }
    } else {
        for chunk in planned.chunks_mut(CHUNK) {
            write(&st, &ctx, &v, chunk, &mut out).await;
        }
    }
    let mut answer = json!({
        "dry_run": b.dry_run,
        "matched": matched,
        "updated": out.updated,
        "unchanged": out.unchanged,
        "failed": out.failed,
    });
    if b.dry_run {
        answer["issues"] = json!(shown);
        if over {
            answer["over_cap"] = json!(format!(
                "{matched} issues match, at most {CAP} can be changed: narrow the filter"
            ));
        }
    }
    Ok(Json(answer))
}

/// The issues `b` picks, in order. Names in an `issues` list that name no issue go to `out`.
async fn pick(
    st: &AppState,
    a: &Authed,
    ctx: &AuthCtx,
    v: &View,
    b: &Bulk,
    now: i64,
    out: &mut Outcome,
) -> ApiResult<Vec<Row>> {
    let given = [b.filter.is_some(), b.view.is_some(), b.issues.is_some()];
    if given.iter().filter(|g| **g).count() != 1 {
        return Err(ApiError::bad(
            "pick the issues with exactly one of filter, view and issues",
        ));
    }
    if let Some(f) = &b.filter {
        if f.is_empty() {
            return Err(ApiError::bad(
                "the filter is empty: it would pick every issue",
            ));
        }
        // An unknown team would otherwise narrow nothing.
        if let Some(t) = &f.team
            && resolve_team(v, t).is_none()
        {
            return Err(ApiError::bad(format!("unknown team: {t}")));
        }
        let filter = IssueFilter {
            q: f.q.clone(),
            title: f.title.clone(),
            state: f.state.clone(),
            assignee: f.assignee,
            delegate: f.delegate.clone(),
            team: f.team.clone(),
            project: f.project.clone(),
            label: f.label.clone(),
            cycle: f.cycle.clone(),
            open: f.open.unwrap_or(false),
        };
        return Ok(matching(v, ctx.user_id, now, filter)?
            .into_iter()
            .cloned()
            .collect());
    }
    if let Some(name) = &b.view {
        return crate::api_bulk_view::issues_of(st, a, ctx, v, name).await;
    }
    let mut rows: Vec<Row> = vec![];
    for name in b.issues.iter().flatten() {
        match resolve_issue(v, name) {
            Some(r) if !rows.iter().any(|x| x.id == r.id) => rows.push(r),
            Some(_) => {}
            None => out.fail(name, "issue not found"),
        }
    }
    if rows.is_empty() && out.failed.is_empty() {
        return Err(ApiError::bad("issues is empty"));
    }
    Ok(rows)
}

/// What `patch` writes on `row`, if the caller may change it and it is valid in its team.
async fn plan(
    st: &AppState,
    ctx: &AuthCtx,
    v: &View,
    row: &Row,
    patch: &Patch,
    now: i64,
) -> Result<Planned, String> {
    match st.engine.check_update(ctx, ModelKind::Issue, row.id).await {
        Ok(_) => {}
        Err(EngineError::Denied(d)) => return Err(format!("not allowed: {d}")),
        Err(EngineError::BadRequest(m)) => return Err(m),
        Err(e) => return Err(e.to_string()),
    }
    let Change {
        fields,
        labels,
        ops,
    } = change_of(v, row, patch, now).map_err(|e| e.1)?;
    Ok(Planned {
        row: row.clone(),
        name: String::new(),
        fields,
        labels,
        ops,
    })
}

/// The fields of `p` that differ from what `row` holds, merged labels included.
fn changed(row: &Row, p: &Planned) -> Fields {
    let mut fields = p.fields.clone();
    if let Some(edit) = &p.labels {
        edit.merge(Some(row), &mut fields);
    }
    fields.retain(|k, new| match (k.as_str(), &*new) {
        // The same labels in another order are the same labels.
        ("label_ids", Value::Ids(ids)) => {
            let mut new = ids.clone();
            let mut old = row.ids("label_ids").to_vec();
            new.sort();
            old.sort();
            new != old
        }
        (_, new) => row.get(k).unwrap_or(&Value::Null) != new,
    });
    fields
}

/// Whether `op` (a milestone write) changes anything `v` holds.
fn op_changes(v: &View, op: &Op) -> bool {
    match op {
        Op::Update { model, id, fields } => v.get(*model, *id).is_none_or(|r| {
            fields
                .iter()
                .any(|(k, new)| r.get(k).unwrap_or(&Value::Null) != new)
        }),
        // Clearing a milestone the issue never had.
        Op::Insert { model, fields, .. } if *model == ModelKind::IssueMilestone => {
            fields.get("milestone_id").is_some_and(|m| !m.is_null())
        }
        _ => true,
    }
}

/// The names of what `p` would change.
fn would_change(v: &View, p: &Planned) -> Vec<String> {
    let mut names: Vec<String> = changed(&p.row, p).into_keys().collect();
    if p.ops.iter().any(|op| op_changes(v, op)) {
        names.push("milestone".into());
    }
    names.sort();
    names
}

/// Writes one chunk in one transaction; if it is refused, each of its issues alone, so that only
/// the issues at fault fail.
async fn write(st: &AppState, ctx: &AuthCtx, v: &View, chunk: &mut [Planned], out: &mut Outcome) {
    // The labels to merge are read again under their locks: the snapshot may be behind.
    let locked: Vec<Uuid> = chunk
        .iter()
        .filter(|p| p.labels.is_some())
        .map(|p| p.row.id)
        .collect();
    let held = if locked.is_empty() {
        None
    } else {
        match Held::take(st, &locked).await {
            Ok(h) => Some(h),
            Err(e) => {
                for p in chunk.iter() {
                    out.fail(&p.name, &e.1);
                }
                return;
            }
        }
    };
    let mut each: Vec<(String, Vec<Op>)> = vec![];
    for p in chunk.iter_mut() {
        if p.labels.is_some() {
            match st
                .store
                .get(ctx.workspace_id, ModelKind::Issue, p.row.id)
                .await
            {
                Ok(Some(fresh)) => p.row = fresh,
                Ok(None) => {
                    out.fail(&p.name, "issue not found");
                    continue;
                }
                Err(e) => {
                    out.fail(&p.name, e);
                    continue;
                }
            }
        }
        let fields = changed(&p.row, p);
        let mut ops = vec![];
        if !fields.is_empty() {
            ops.push(Op::Update {
                model: ModelKind::Issue,
                id: p.row.id,
                fields,
            });
        }
        ops.extend(p.ops.drain(..).filter(|op| op_changes(v, op)));
        if ops.is_empty() {
            out.unchanged.push(p.name.clone());
        } else {
            each.push((p.name.clone(), ops));
        }
    }
    let all: Vec<Op> = each.iter().flat_map(|(_, ops)| ops.clone()).collect();
    if !all.is_empty() {
        if run(st, ctx, all).await.is_ok() {
            out.updated.extend(each.into_iter().map(|(name, _)| name));
        } else {
            for (name, ops) in each {
                match run(st, ctx, ops).await {
                    Ok(_) => out.updated.push(name),
                    Err(e) => out.fail(&name, e.1),
                }
            }
        }
    }
    if let Some(held) = held
        && let Err(e) = held.release().await
    {
        tracing::warn!(error = %e.1, "bulk update: releasing label locks");
    }
}
