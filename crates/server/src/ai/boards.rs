//! What is particular to the agent changing dashboards: what a person is shown before saying
//! yes (the figures of the charts, as they would see them), the limits, and how it is undone.
//!
//! Owns: `is`, `shown`, `drawn`, `spent`, `Before`. Depends on: `workspace` for the call itself.
//! Not allowed: writing anything but the undoing.
use super::read::{self, unavailable};
use crate::api::view;
use crate::state::AppState;
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use model::*;
use protocol::Op;
use serde_json::{Value as J, json};
use sqlx::PgConnection;
use tools::{ActingContext, Target, ToolError};
use tower::ServiceExt as _;
use uuid::Uuid;

pub(super) const CREATE: &str = "create_dashboard";
const UPDATE: &str = "update_dashboard";
/// Most dashboards a workspace holds before the agent stops adding to them.
const MOST: usize = 50;
/// Most a run creates.
const PER_RUN: i64 = 3;
/// Longest list of bars said for one chart.
const BARS: usize = 6;

pub(super) fn is(tool: &str) -> bool {
    tool == CREATE || tool == UPDATE
}

/// Whether `run` has created, or is waiting to create, as many dashboards as one may.
pub(super) async fn spent(
    tx: &mut PgConnection,
    run: Option<Uuid>,
    call: Uuid,
) -> sqlx::Result<bool> {
    let made = sqlx::query_scalar!(
        r#"SELECT count(*) AS "made!" FROM ai_tool_calls
           WHERE run_id = $1 AND tool = $2 AND id <> $3
             AND status IN ('waiting', 'allowed', 'done', 'undone')"#,
        run,
        CREATE,
        call
    )
    .fetch_one(tx)
    .await?;
    Ok(made >= PER_RUN)
}

/// A dashboard as it was, to tell whether it changed and to put it back.
#[derive(PartialEq, Eq)]
pub(super) struct Before {
    pub id: Uuid,
    name: String,
    tiles: String,
}

impl Before {
    fn of(row: &Row) -> Before {
        Before {
            id: row.id,
            name: row.str("name").to_string(),
            tiles: row.str("tiles").to_string(),
        }
    }

    fn version(&self) -> String {
        tools::input_hash(&self.name, &json!(self.tiles))
    }

    fn json(&self) -> J {
        json!({ "name": self.name, "tiles": self.tiles })
    }
}

/// The dashboard `wanted` names, by id or name, as `ctx`'s person sees it.
async fn found(st: &AppState, ctx: &ActingContext, wanted: &str) -> Result<Before, ToolError> {
    let v = view(st, &read::auth(ctx))
        .await
        .map_err(|e| unavailable(e.1))?;
    crate::api_planning::find(&v, ModelKind::Dashboard, "name", wanted, |_| true)
        .map(Before::of)
        .map_err(|e| ToolError::Invalid(e.1))
}

/// Refuse a new dashboard in a workspace that holds enough of them.
async fn room(st: &AppState, ctx: &ActingContext) -> Result<(), ToolError> {
    let v = view(st, &read::auth(ctx))
        .await
        .map_err(|e| unavailable(e.1))?;
    if v.of(ModelKind::Dashboard).count() >= MOST {
        return Err(ToolError::Invalid(format!(
            "the workspace already has {MOST} dashboards"
        )));
    }
    Ok(())
}

/// What must still hold when the call is shown and again when it runs: the dashboard it
/// changes, or room for the one it creates.
pub(super) async fn standing(
    st: &AppState,
    ctx: &ActingContext,
    tool: &str,
    input: &J,
) -> Result<Option<Before>, ToolError> {
    one_line(input)?;
    if tool == CREATE {
        room(st, ctx).await?;
        return Ok(None);
    }
    let wanted = input["dashboard"]
        .as_str()
        .ok_or_else(|| ToolError::Invalid("which dashboard?".into()))?;
    found(st, ctx, wanted).await.map(Some)
}

pub(super) fn target(before: &Before) -> Target {
    Target {
        kind: "dashboard".into(),
        id: before.id.to_string(),
        version: Some(before.version()),
    }
}

/// Refuse to act if the dashboard is no longer as `expected` shows it.
pub(super) fn unchanged(before: &Before, expected: &[Target]) -> Result<(), ToolError> {
    let same = expected.contains(&target(before));
    same.then_some(()).ok_or_else(|| {
        ToolError::TargetChanged(format!("{} changed since it was shown", before.name))
    })
}

/// Ask the preview for the charts with their figures, with the key `token`; nothing is saved.
/// What is out of the lists, too many or not the person's is refused there.
pub(super) async fn drawn(
    st: &AppState,
    ctx: &ActingContext,
    token: &str,
    tiles: &J,
) -> Result<(StatusCode, J), ToolError> {
    let body = json!({ "workspace": ctx.workspace, "tiles": tiles });
    let request = Request::post("/api/v1/dashboard-preview")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .map_err(unavailable)?;
    let api = crate::api_planning::routes().with_state(st.clone());
    let response = match api.oneshot(request).await {
        Ok(response) => response,
        Err(never) => match never {},
    };
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 12 * 1024 * 1024)
        .await
        .map_err(unavailable)?;
    Ok((status, serde_json::from_slice(&bytes).unwrap_or_default()))
}

/// Text someone wrote, kept to its own line so that it cannot pass for part of the summary.
fn line(v: &J) -> String {
    let text = v.as_str().unwrap_or_default();
    text.split(|c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words for one chart and its figures.
fn chart(n: usize, shown: &J) -> String {
    let (tile, figures) = (&shown["tile"], &shown["figures"]);
    let said = |v: &J| line(v).replace('_', " ");
    let mut out = format!(
        "{}. {} of {}",
        n + 1,
        said(&tile["kind"]),
        said(&tile["measure"])
    );
    let columns = tile["kind"] == "columns";
    if columns {
        out += &format!(" by {}", said(&tile["slice"]));
        if !tile["segment"].is_null() {
            out += &format!(", split by {}", said(&tile["segment"]));
        }
    }
    out += &format!(": {} ({} issues)", figures["value"], figures["issues"]);
    if let Some(bars) = figures["bars"].as_array().filter(|_| columns) {
        let part = |p: &J| {
            let segments = figures["segments"].as_array();
            let named = segments.and_then(|s| s.iter().find(|s| s["key"] == p["key"]));
            format!(
                "{} {}",
                line(named.map_or(&J::Null, |s| &s["name"])),
                p["value"]
            )
        };
        let listed: Vec<String> = bars
            .iter()
            .take(BARS)
            .map(|b| {
                let mut bar = format!("{} {}", line(&b["name"]), b["value"]);
                let parts = b["parts"].as_array().filter(|p| !p.is_empty());
                if let Some(parts) = parts {
                    let split: Vec<String> = parts.iter().take(BARS).map(part).collect();
                    bar += &format!(" ({})", split.join(", "));
                }
                bar
            })
            .collect();
        if !listed.is_empty() {
            let more = if bars.len() > BARS { ", …" } else { "" };
            out += &format!("; {}{more}", listed.join(", "));
        }
    }
    if let Some(periods) = figures["trend"]
        .as_array()
        .filter(|_| tile["kind"] == "trend")
    {
        let last = &periods[periods.len().saturating_sub(BARS)..];
        for p in last {
            let day = crate::api_planning::format_day(p["start"].as_i64().unwrap_or_default());
            out += &format!(
                "; from {day}: {} created, {} completed",
                p["created"], p["completed"]
            );
        }
    }
    out
}

/// What a person reads before saying yes. `drawn` is the preview of the charts, if any are
/// given.
pub(super) fn shown(input: &J, before: Option<&Before>, drawn: Option<&J>) -> String {
    let name = input["name"].is_string().then(|| line(&input["name"]));
    let mut out = match before {
        None => format!(
            "Create a dashboard “{}”",
            name.as_deref().unwrap_or_default()
        ),
        Some(b) => format!("Change the dashboard “{}”", line(&json!(b.name))),
    };
    if let (Some(_), Some(name)) = (before, &name) {
        out += &format!("\nNew name: {name}");
    }
    out += "\nEveryone in the workspace sees it, each with the figures of what they may read.";
    let asked = input["tiles"].as_array();
    let charts = drawn.and_then(|d| d["tiles"].as_array());
    if let Some(charts) = charts {
        if let Some(b) = before {
            let held: Vec<J> = serde_json::from_str(&b.tiles).unwrap_or_default();
            out += &format!("\nThese charts replace the {} there:", held.len());
        }
        for (n, one) in charts.iter().enumerate() {
            out += "\n";
            out += &chart(n, one);
            // A chart narrowed to a team, a project or a view is said by the name asked for.
            for of in ["team", "project", "view"] {
                if let Some(named) = asked.and_then(|a| a.get(n)).map(|a| line(&a[of]))
                    && !named.is_empty()
                {
                    out += &format!(" [{of} {named}]");
                }
            }
        }
    } else if before.is_some() {
        out += "\nIts charts stay as they are.";
    }
    out
}

/// A name is one line: refused otherwise, as it is read by whoever approves.
fn one_line(input: &J) -> Result<(), ToolError> {
    let odd = input["name"]
        .as_str()
        .is_some_and(|n| line(&input["name"]) != n);
    if odd {
        return Err(ToolError::Invalid("a name is one line".into()));
    }
    Ok(())
}

/// How to take back what was done: what the dashboard was, and what the write said it left.
pub(super) fn undo_of(answer: &J, before: Option<&Before>) -> Option<J> {
    Some(json!({
        "dashboard": answer["id"].as_str()?,
        "before": before.map(Before::json),
        "after": { "name": answer["name"], "tiles": answer["tiles"] },
    }))
}

/// Delete what was created, or put back what was there, unless it changed since.
pub(super) async fn undo(st: &AppState, ctx: &ActingContext, undo: &J) -> Result<(), ToolError> {
    let id = undo["dashboard"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| ToolError::Invalid("this cannot be undone".into()))?;
    let v = view(st, &read::auth(ctx))
        .await
        .map_err(|e| unavailable(e.1))?;
    let row = v
        .get(ModelKind::Dashboard, id)
        .ok_or_else(|| ToolError::Invalid("it is no longer there".into()))?;
    let now = crate::api_planning::dashboards::dashboard_json(&v, row);
    if now["name"] != undo["after"]["name"] || now["tiles"] != undo["after"]["tiles"] {
        return Err(ToolError::TargetChanged(format!(
            "{} changed since: open it to decide",
            row.str("name")
        )));
    }
    let model = ModelKind::Dashboard;
    let op = match undo["before"].as_object() {
        None => Op::Delete { model, id },
        Some(before) => {
            let fields = ["name", "tiles"]
                .into_iter()
                .filter_map(|f| {
                    let value = before.get(f)?.as_str()?;
                    Some((f.to_string(), Value::Str(value.to_string())))
                })
                .collect();
            Op::Update { model, id, fields }
        }
    };
    crate::api::run(st, &read::auth(ctx), vec![op])
        .await
        .map(|_| ())
        .map_err(|e| ToolError::Invalid(e.1))
}
