//! Rows of any kind, read and written as the desktop sees them.
//!
//! Most screens need no rule of their own: a cycle, a document or a team setting is a row, and
//! the engine already says who may change it and what it may point at. These two routes carry
//! those rows, so a new screen does not need a new endpoint. Screens with rules of their own
//! (issue lists, the issue page, the inbox) keep their own routes.
//!
//! One file per concern: `value` (JSON and stored values), `ids` (derived row ids), `write`
//! (requests to sync operations), `typescript` (the client's row types).
//! Owns: the `/api/web/workspaces/{ws}/records` routes.
mod ids;
pub mod typescript;
mod value;
mod write;

use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::{
    Json,
    extract::{Path, Query},
};
use model::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json_};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Most listings one request may ask for.
const LISTINGS_MAX: usize = 20;

#[derive(Serialize, ToSchema)]
pub struct Records {
    /// Each row's fields by name, `id` among them. Rich text is `{lines, version}`.
    #[schema(value_type = Vec<Object>)]
    pub rows: Vec<Map<String, Json_>>,
}

/// Narrows a listing to the rows whose `field` is, or lists, `value`.
#[derive(Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Filter {
    pub field: Option<String>,
    pub value: Option<Uuid>,
}

#[derive(Deserialize)]
struct ModelPath {
    model: String,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_records))
        .routes(routes!(list_many_records, write::write_records))
}

fn model_named(name: &str) -> ApiResult<ModelKind> {
    ModelKind::from_name(name).ok_or_else(|| ApiError::not_found(format!("no records `{name}`")))
}

/// The rows of one kind that you may read.
#[utoipa::path(get, path = "/workspaces/{ws}/records/{model}", operation_id = "listRecords",
    params(("ws" = Uuid, Path), ("model" = String, Path), Filter),
    responses((status = 200, body = Records), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn list_records(
    ws: Workspace,
    Path(path): Path<ModelPath>,
    Query(filter): Query<Filter>,
) -> ApiResult<Json<Records>> {
    listed(&ws, &path.model, &filter).map(Json)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ManyParams {
    /// The listings wanted, comma separated: a kind, or `kind:field:id` for the rows whose
    /// `field` is, or lists, `id`. At most 20.
    of: String,
}

#[derive(Serialize, ToSchema)]
pub struct ManyRecords {
    /// One listing for each asked, in the order asked.
    pub listings: Vec<Records>,
}

/// Several listings in one answer, all as of the same point.
#[utoipa::path(get, path = "/workspaces/{ws}/records", operation_id = "listManyRecords",
    params(("ws" = Uuid, Path), ManyParams),
    responses((status = 200, body = ManyRecords), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn list_many_records(
    ws: Workspace,
    Query(q): Query<ManyParams>,
) -> ApiResult<Json<ManyRecords>> {
    let wanted: Vec<&str> = q.of.split(',').collect();
    if wanted.len() > LISTINGS_MAX {
        return Err(ApiError::bad(format!(
            "at most {LISTINGS_MAX} listings in one request"
        )));
    }
    let listings = wanted
        .into_iter()
        .map(|wanted| {
            let (model, filter) = match wanted.split_once(':') {
                None => (wanted, Filter::default()),
                Some((model, rest)) => {
                    let (field, value) = rest
                        .split_once(':')
                        .and_then(|(field, id)| Some((field, id.parse::<Uuid>().ok()?)))
                        .ok_or_else(|| ApiError::bad(format!("not a listing: `{wanted}`")))?;
                    let filter = Filter {
                        field: Some(field.to_string()),
                        value: Some(value),
                    };
                    (model, filter)
                }
            };
            listed(&ws, model, &filter)
        })
        .collect::<ApiResult<_>>()?;
    Ok(Json(ManyRecords { listings }))
}

fn listed(ws: &Workspace, name: &str, filter: &Filter) -> ApiResult<Records> {
    let model = model_named(name)?;
    let wanted = match (&filter.field, filter.value) {
        (None, None) => None,
        (Some(field), Some(value)) => {
            meta(model)
                .field(field)
                .ok_or_else(|| ApiError::bad(format!("{name} has no `{field}`")))?;
            Some((field.as_str(), value))
        }
        _ => return Err(ApiError::bad("send both `field` and `value`, or neither")),
    };
    let mut rows: Vec<&Row> = ws
        .rows(model)
        .filter(|r| {
            wanted.is_none_or(|(field, id)| {
                // The row's own id is not among its references.
                (field == "id" && r.id == id)
                    || r.id_field(field) == Some(id)
                    || r.ids(field).contains(&id)
            })
        })
        .collect();
    rows.sort_by_key(|r| r.id);
    Ok(Records {
        rows: rows.into_iter().map(value::row).collect(),
    })
}
