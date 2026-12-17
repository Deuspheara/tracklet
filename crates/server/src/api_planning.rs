//! The public API for what is kept around issues: cycles, saved views, dashboards and
//! documents. Rows are named by id or by name, dates are `YYYY-MM-DD`, and "none" clears a field.
//!
//! Owns: `routes`, the lookups and value forms shared by the public API (`find`, `person`,
//! `parse_day`, `format_day`, `date_value`, `word`). Entry point: `routes` (merged by `lib.rs`).
//! Depends on: `api` (view, writes), the same pipeline and permissions.
pub(crate) mod cycles;
pub(crate) mod dashboard_preview;
pub(crate) mod dashboards;
pub(crate) mod documents;
mod view_filter;
pub(crate) mod views;

pub(crate) use cycles::cycle_id;

use crate::api::{View, resolve_ws, view};
use crate::{error::*, state::*};
use axum::Router;
use model::*;
use serde::Deserialize;
use sync_server::AuthCtx;
use utoipa::ToSchema;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(cycles::routes())
        .merge(views::routes())
        .merge(dashboards::routes())
        .merge(dashboard_preview::routes())
        .merge(documents::routes())
}

/// Who is asking, and what they may read.
pub(crate) async fn context(
    st: &AppState,
    a: &Authed,
    ws: Option<Uuid>,
) -> ApiResult<(AuthCtx, View)> {
    let ws = resolve_ws(a, &crate::api::Ws { workspace: ws })?;
    let ctx = st.ctx_for(a, ws).await?;
    let v = view(st, &ctx).await?;
    Ok((ctx, v))
}

pub(crate) fn live(r: &Row) -> bool {
    r.get("archived_at").is_none_or(Value::is_null)
}

/// The one row of `kind` that `wanted` names: its id, or what its `label` field says.
pub(crate) fn find<'a>(
    v: &'a View,
    kind: ModelKind,
    label: &str,
    wanted: &str,
    among: impl Fn(&Row) -> bool,
) -> ApiResult<&'a Row> {
    let id = Uuid::parse_str(wanted).ok();
    if let Some(r) = id.and_then(|id| v.get(kind, id)).filter(|r| among(r)) {
        return Ok(r);
    }
    let mut named = v
        .of(kind)
        .filter(|r| among(r) && r.str(label).eq_ignore_ascii_case(wanted));
    match (named.next(), named.next()) {
        (Some(r), None) => Ok(r),
        (None, _) => Err(ApiError::not_found(format!(
            "unknown {}: {wanted}",
            kind.name()
        ))),
        _ => Err(ApiError::bad(format!(
            "several {}s are called {wanted}: use the id",
            kind.name()
        ))),
    }
}

/// The user `wanted` names: "me" (the caller), an id, a name or an email address.
pub(crate) fn person(v: &View, me: Uuid, wanted: &str) -> ApiResult<Uuid> {
    if wanted.eq_ignore_ascii_case("me") {
        return Ok(me);
    }
    find(v, ModelKind::User, "name", wanted, |_| true)
        .or_else(|e| find(v, ModelKind::User, "email", wanted, |_| true).map_err(|_| e))
        .map(|u| u.id)
}

/// The number a word of the API stands for: its place in `words`.
pub(crate) fn word(words: &[&str], wanted: &str, what: &str) -> ApiResult<i64> {
    words
        .iter()
        .position(|w| w.eq_ignore_ascii_case(wanted))
        .map(|at| at as i64)
        .ok_or_else(|| ApiError::bad(format!("{what} must be one of {}", words.join(", "))))
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date.
pub(crate) fn parse_day(text: &str) -> ApiResult<i64> {
    iso_day(text).ok_or_else(|| ApiError::bad(format!("not a date (YYYY-MM-DD): {text}")))
}

pub(crate) fn format_day(day: i64) -> String {
    let (y, m, d) = civil_date(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// A date field as asked for: a day, or "none" to clear it.
pub(crate) fn date_value(text: &str) -> ApiResult<Value> {
    if text.eq_ignore_ascii_case("none") {
        Ok(Value::Null)
    } else {
        parse_day(text).map(Value::Int)
    }
}

/// A whole number or the word "none", as a field that can be cleared is sent.
#[derive(Deserialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum NumberOrNone {
    Number(i64),
    Word(String),
}

impl NumberOrNone {
    pub(crate) fn value(&self) -> ApiResult<Value> {
        match self {
            NumberOrNone::Number(n) => Ok(Value::Int(*n)),
            NumberOrNone::Word(w) if w.eq_ignore_ascii_case("none") => Ok(Value::Null),
            NumberOrNone::Word(w) => w
                .parse()
                .map(Value::Int)
                .map_err(|_| ApiError::bad(format!("not a number or \"none\": {w}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_and_nonsense_is_refused() {
        for (text, day) in [
            ("1970-01-01", 0),
            ("2024-02-29", 19_782),
            ("2026-11-27", 20_784),
        ] {
            assert_eq!(parse_day(text).ok(), Some(day), "{text}");
            assert_eq!(format_day(day), text);
        }
        for text in ["2025-02-29", "2026-13-01", "26-01-01", "today", "2026-01"] {
            assert!(parse_day(text).is_err(), "{text}");
        }
    }
}
