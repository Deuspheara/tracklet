//! How issues relate: what blocks what, what is related and what duplicates what.
//!
//! One row joins a pair of issues; "blocked by" and "duplicated by" are that row read from the
//! other end.
//! Owns: the relation handlers.
use super::detail::{IssuePath, detail};
use super::dto::*;
use super::present;
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Path};
use model::*;
use protocol::Op;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct NewRelation {
    /// What the issue of the path is to the other one.
    pub kind: RelationKind,
    /// The other issue: an id or an identifier.
    pub other: String,
}

/// Relate an issue to another. Marking one as a duplicate also closes it.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/relations", operation_id = "addRelation",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = NewRelation,
    responses((status = 200, body = IssueDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_relation(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<NewRelation>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?.id;
    let other = present::find(&ws, &b.other)?.id;
    let ops = relate(&ws, b.kind, issue, other)?;
    ws.write(ops).await?;
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

/// The operations that make `issue` the `kind` of `other`.
pub(super) fn relate(
    ws: &Workspace,
    kind: RelationKind,
    issue: Uuid,
    other: Uuid,
) -> ApiResult<Vec<Op>> {
    if issue == other {
        return Err(ApiError::bad("an issue cannot be related to itself"));
    }
    // A second relation between the two would repeat or contradict the first.
    if related(ws, issue, other) {
        return Err(ApiError::bad("those issues are already related"));
    }
    let (from, to, kind) = stored(kind, issue, other);
    let source = present::find(ws, &from.to_string())?;
    let team_id = source.id_field("team_id").unwrap_or_default();
    let id = Uuid::now_v7();
    let relation = IssueRelation {
        id,
        team_id,
        issue_id: from,
        related_issue_id: to,
        kind,
    };
    let mut ops = vec![Op::Insert {
        model: ModelKind::IssueRelation,
        id,
        fields: relation.to_fields(),
    }];
    if kind == RELATION_DUPLICATE {
        ops.extend(close_as_duplicate(ws, source, team_id));
    }
    Ok(ops)
}

#[derive(Deserialize)]
pub struct RelationPath {
    pub issue: String,
    pub relation: Uuid,
}

/// Remove a relation.
#[utoipa::path(delete, path = "/workspaces/{ws}/issues/{issue}/relations/{relation}", operation_id = "removeRelation",
    params(("ws" = Uuid, Path), ("issue" = String, Path), ("relation" = Uuid, Path)),
    responses((status = 200, body = IssueDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_relation(
    mut ws: Workspace,
    Path(p): Path<RelationPath>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?.id;
    ws.row(ModelKind::IssueRelation, p.relation)
        .filter(|r| [r.id_field("issue_id"), r.id_field("related_issue_id")].contains(&Some(issue)))
        .ok_or_else(|| ApiError::not_found("relation not found"))?;
    ws.write(vec![Op::Delete {
        model: ModelKind::IssueRelation,
        id: p.relation,
    }])
    .await?;
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

/// The row that says "`issue` is `kind` of `other`", as `(from, to, stored kind)`.
fn stored(kind: RelationKind, issue: Uuid, other: Uuid) -> (Uuid, Uuid, i64) {
    match kind {
        RelationKind::Blocks => (issue, other, RELATION_BLOCKS),
        RelationKind::BlockedBy => (other, issue, RELATION_BLOCKS),
        RelationKind::Related => (issue, other, RELATION_RELATED),
        RelationKind::DuplicateOf => (issue, other, RELATION_DUPLICATE),
        RelationKind::DuplicatedBy => (other, issue, RELATION_DUPLICATE),
    }
}

/// The relation rows naming `issue` at either end.
pub fn touching(ws: &Workspace, issue: Uuid) -> impl Iterator<Item = &Row> {
    let from = ws.rows_of(ModelKind::IssueRelation, "issue_id", issue);
    let to = ws
        .rows_of(ModelKind::IssueRelation, "related_issue_id", issue)
        .filter(move |r| r.id_field("issue_id") != Some(issue));
    from.chain(to)
}

fn related(ws: &Workspace, a: Uuid, b: Uuid) -> bool {
    touching(ws, a).any(|r| {
        let ends = (r.id_field("issue_id"), r.id_field("related_issue_id"));
        ends == (Some(a), Some(b)) || ends == (Some(b), Some(a))
    })
}

/// A duplicate leaves the triage queue and takes the team's "Duplicate" status, else it stays as
/// it is if already canceled, else it takes the first canceled status.
fn close_as_duplicate(ws: &Workspace, issue: &Row, team: Uuid) -> Vec<Op> {
    let mut ops = vec![];
    let triage = issue_triage_id(issue.id);
    if ws.row(ModelKind::IssueTriage, triage).is_some() {
        ops.push(Op::Delete {
            model: ModelKind::IssueTriage,
            id: triage,
        });
    }
    let now = issue.id_field("state_id");
    let mut canceled: Vec<&Row> = ws
        .rows_of(ModelKind::WorkflowState, "team_id", team)
        .filter(|s| s.int("kind") == STATE_CANCELED)
        .collect();
    canceled.sort_by_key(|s| s.str("position"));
    let state = canceled
        .iter()
        .find(|s| s.str("name").eq_ignore_ascii_case("duplicate"))
        .or_else(|| canceled.iter().find(|s| Some(s.id) == now))
        .or_else(|| canceled.first())
        .map(|s| s.id);
    if let Some(state) = state.filter(|s| Some(*s) != now) {
        ops.push(Op::Update {
            model: ModelKind::Issue,
            id: issue.id,
            fields: Fields::from([("state_id".to_string(), Value::Id(state))]),
        });
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reverse_readings_swap_the_ends() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        assert_eq!(
            stored(RelationKind::BlockedBy, a, b),
            stored(RelationKind::Blocks, b, a)
        );
        assert_eq!(
            stored(RelationKind::DuplicatedBy, a, b),
            stored(RelationKind::DuplicateOf, b, a)
        );
    }
}
