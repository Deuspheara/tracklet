//! Who prepared a change and who validated it (TRK-444), worked out from the call behind it. A
//! call that does not say (made before this was recorded) has no signature: nothing is made up.
//!
//! Owns: `Signature`, `of_calls`, `of_key`. Reads `ai_tool_calls`, `ai_approvals`, `accounts`.
//! Not allowed: writing, or deciding who may see a line.
//!
//! Product choices, each in one place here: the validator's name is told to whoever sees the
//! line; a change by an agent from outside (key or connected app) names a validator only when
//! a person approved it; a change of the built-in assistant made without a request is
//! `automatic`.
use serde::Serialize;
use sqlx::PgPool;
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PreparedBy {
    /// The built-in assistant.
    Assistant,
    /// An API key.
    Key,
    /// A connected app.
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum How {
    Approved,
    /// Approved after the person changed it.
    ApprovedEdited,
    /// Let through under a batch a person had allowed.
    Batch,
    /// Nobody was asked.
    Automatic,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Signature {
    pub prepared_by: PreparedBy,
    /// The key's or app's name, told to its owner and to admins.
    pub prepared_name: Option<String>,
    /// Who it was prepared for; `null`: a former member.
    pub for_name: Option<String>,
    /// Who approved it. `null` with `how` `approved`, `approved_edited` or `batch`: a former
    /// member.
    pub validated_by: Option<String>,
    /// `null` for an agent from outside whose change nobody approved: only who prepared it is
    /// said.
    pub how: Option<How>,
    /// When it was approved, in ms since the epoch.
    pub at: Option<i64>,
}

/// What is known of one call.
pub(crate) struct Signed {
    signature: Signature,
    /// The person the call acted for.
    pub(crate) on_behalf_of: Uuid,
    pub(crate) run: Option<Uuid>,
}

impl Signed {
    /// The signature, with the key's or app's name only for a reader told it.
    pub(crate) fn told(&self, name: bool) -> Signature {
        let mut signature = self.signature.clone();
        if !name {
            signature.prepared_name = None;
        }
        signature
    }
}

/// The signature of a change an outside agent made past the gate, with a key or app: who
/// prepared it, and for whom.
pub(crate) fn of_key(app: bool, name: Option<String>, for_name: Option<String>) -> Signature {
    Signature {
        prepared_by: if app {
            PreparedBy::App
        } else {
            PreparedBy::Key
        },
        prepared_name: name,
        for_name,
        validated_by: None,
        how: None,
        at: None,
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    on_behalf_of: Uuid,
    run_id: Option<Uuid>,
    app: bool,
    key: bool,
    name: Option<String>,
    for_name: Option<String>,
    unasked: Option<bool>,
    batched: bool,
    edited: Option<bool>,
    validator: Option<String>,
    at: Option<i64>,
}

/// The signatures of those of `calls` of `ws` that have one. Only calls that were carried out.
pub(crate) async fn of_calls(
    pg: &PgPool,
    ws: Uuid,
    calls: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Signed>> {
    if calls.is_empty() {
        return Ok(HashMap::new());
    }
    // `p` is the call's own approval, `b` the approval whose batch let it through.
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT c.id, c.on_behalf_of, c.run_id,
                c.grant_id IS NOT NULL AS app,
                c.run_id IS NULL AND k.token_hash IS NOT NULL AS key,
                coalesce(o.name, CASE WHEN c.run_id IS NULL THEN k.name END) AS name,
                a.name AS for_name, c.unasked, b.id IS NOT NULL AS batched, p.edited,
                v.name AS validator,
                (extract(epoch FROM coalesce(p.decided_at, b.decided_at)) * 1000)::bigint AS at
         FROM ai_tool_calls c
         LEFT JOIN ai_approvals p ON p.call_id = c.id AND p.status = 'approved'
         LEFT JOIN ai_approvals b ON b.id = c.approval_id
         LEFT JOIN accounts v ON v.id = coalesce(p.decided_by, b.decided_by)
         LEFT JOIN accounts a ON a.id = c.on_behalf_of
         LEFT JOIN oauth_grants g ON g.id = c.grant_id
         LEFT JOIN oauth_clients o ON o.client_id = g.client_id
         LEFT JOIN api_tokens k ON k.id = c.token_id AND k.kind <> 'session'
         WHERE c.workspace_id = $1 AND c.id = ANY($2) AND c.status IN ('done', 'undone')",
    )
    .bind(ws)
    .bind(calls)
    .fetch_all(pg)
    .await?;
    Ok(rows.into_iter().filter_map(signed).collect())
}

fn signed(r: Row) -> Option<(Uuid, Signed)> {
    // How a person let it through; `None`: nobody was asked.
    let approved = match (r.edited, r.batched) {
        (Some(true), _) => Some(How::ApprovedEdited),
        (Some(false), _) => Some(How::Approved),
        (None, true) => Some(How::Batch),
        (None, false) => None,
    };
    let signature = if r.app || r.key {
        let mut signature = of_key(r.app, r.name, r.for_name);
        if approved.is_some() {
            signature.validated_by = r.validator;
            signature.how = approved;
            signature.at = r.at;
        }
        signature
    } else {
        let how = match (approved, r.unasked) {
            (Some(how), _) => how,
            (None, Some(true)) => How::Automatic,
            (None, _) => return None,
        };
        Signature {
            prepared_by: PreparedBy::Assistant,
            prepared_name: None,
            for_name: r.for_name,
            validated_by: r.validator,
            how: Some(how),
            at: r.at,
        }
    };
    let signed = Signed {
        signature,
        on_behalf_of: r.on_behalf_of,
        run: r.run_id,
    };
    Some((r.id, signed))
}
