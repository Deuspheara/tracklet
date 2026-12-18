//! Figures about the issues of a query: a measure split by a property, and what was made and
//! finished over time. The measures are the desktop's.
//!
//! Owns: `GET /api/web/workspaces/{ws}/insights`.
use super::display::{Display, Grouping};
use super::group::{Grouper, Heading};
use super::history;
use super::select::{DAY_MS, ListParams, Selected, Selection, select};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Query};
use model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Most periods of the trend, the latest ones.
const PERIODS: usize = 26;

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    #[default]
    Count,
    /// The sum of the estimates.
    Estimate,
    /// Days from filed to done, the median of those done.
    LeadTime,
    /// Days from first started to done, the median of those done.
    CycleTime,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct InsightParams {
    #[serde(default)]
    #[param(inline)]
    pub measure: Measure,
    /// A grouping, as display options name them; "Status" when absent.
    pub by: Option<String>,
    /// A second grouping that cuts each bar into parts. Medians do not add up, so the durations
    /// have none; neither has the grouping the bars already show.
    pub segment: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Bar {
    /// As a list heading's key.
    pub key: String,
    pub name: String,
    /// The measure over its issues; days for the durations.
    pub value: f64,
    pub issues: usize,
    /// Its parts by the second grouping, in the order of `segments`; empty without one.
    pub parts: Vec<Part>,
}

#[derive(Serialize, ToSchema)]
pub struct Part {
    /// The key of its segment.
    pub key: String,
    pub value: f64,
    pub issues: usize,
}

#[derive(Serialize, ToSchema)]
pub struct Segment {
    /// As a list heading's key.
    pub key: String,
    pub name: String,
}

#[derive(Serialize, ToSchema)]
pub struct Period {
    /// Its first day, counted since 1970-01-01.
    pub start: i64,
    pub created: usize,
    pub completed: usize,
}

#[derive(Serialize, ToSchema)]
pub struct Insights {
    /// Issues looked at.
    pub issues: usize,
    /// The measure over all of them.
    pub value: f64,
    pub bars: Vec<Bar>,
    /// The values of the second grouping that occur, in their usual order.
    pub segments: Vec<Segment>,
    /// "day", "week" or "month".
    pub period: &'static str,
    /// Oldest first.
    pub trend: Vec<Period>,
}

/// Measure the issues a query admits.
#[utoipa::path(get, path = "/workspaces/{ws}/insights", operation_id = "getInsights",
    params(("ws" = Uuid, Path), ListParams, InsightParams),
    responses((status = 200, body = Insights), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
pub async fn insights(
    ws: Workspace,
    Query(params): Query<ListParams>,
    Query(asked): Query<InsightParams>,
) -> ApiResult<Json<Insights>> {
    figures(&ws, &params, &asked).map(Json)
}

/// The figures of one chart, over what `ws`'s caller may read.
fn figures(ws: &Workspace, params: &ListParams, asked: &InsightParams) -> ApiResult<Insights> {
    let by = asked.by.as_deref().map(grouping).transpose()?;
    let segment = asked.segment.as_deref().map(grouping).transpose()?;
    let needed: Vec<Grouping> = [by, segment].into_iter().flatten().collect();
    charted(
        ws,
        &admitted(ws, params, &needed)?,
        Some(params.date(ws.now_ms())),
        asked,
    )
}

/// The issues a chart of `params` counts. Charts with the same parameters can share them.
pub(crate) fn admitted<'a>(
    ws: &'a Workspace,
    params: &ListParams,
    grouped_by: &[Grouping],
) -> ApiResult<Selection<'a>> {
    let display = Display::parse(params.display.as_deref());
    select(ws, params, &display, grouped_by)
}

/// One chart of the issues already picked, as of the reader's `today`.
pub(crate) fn charted(
    ws: &Workspace,
    selection: &Selection,
    today: Option<i64>,
    asked: &InsightParams,
) -> ApiResult<Insights> {
    let by = match asked.by.as_deref() {
        Some(name) => grouping(name)?,
        None => Grouping::Status,
    };
    let durations = matches!(asked.measure, Measure::LeadTime | Measure::CycleTime);
    let segment = asked
        .segment
        .as_deref()
        .map(grouping)
        .transpose()?
        .filter(|segment| *segment != by && !durations);
    let grouper = Grouper::new(ws, &selection.facts);
    let started = match asked.measure {
        Measure::CycleTime => history::first_started(ws),
        _ => HashMap::new(),
    };
    let measure = |found: &[&Selected]| measured(asked.measure, found, &started);
    let all: Vec<&Selected> = selection.issues.iter().collect();
    let segments = segment.map_or_else(Split::new, |s| split(&grouper, &all, s));
    let bars = split(&grouper, &all, by)
        .into_values()
        .map(|(heading, found)| {
            let parts = segment.map_or_else(Split::new, |s| split(&grouper, &found, s));
            Bar {
                key: heading.rank.key.clone(),
                name: heading.name,
                value: measure(&found),
                issues: found.len(),
                parts: parts
                    .into_values()
                    .map(|(heading, found)| Part {
                        key: heading.rank.key,
                        value: measure(&found),
                        issues: found.len(),
                    })
                    .collect(),
            }
        })
        .collect();
    let segments = segments
        .into_values()
        .map(|(heading, _)| Segment {
            key: heading.rank.key,
            name: heading.name,
        })
        .collect();
    let today = today.unwrap_or_else(|| ws.now_ms().div_euclid(DAY_MS));
    let (period, trend) = trend(&all, today);
    Ok(Insights {
        issues: all.len(),
        value: measure(&all),
        bars,
        segments,
        period,
        trend,
    })
}

type Split<'s, 'a> = BTreeMap<super::query::Rank, (Heading, Vec<&'s Selected<'a>>)>;

fn grouping(name: &str) -> ApiResult<Grouping> {
    serde_json::from_value(serde_json::Value::String(name.into()))
        .map_err(|_| ApiError::bad("unknown grouping"))
}

/// The issues under each heading. By label, an issue counts under each of its labels.
fn split<'s, 'a>(grouper: &Grouper, issues: &[&'s Selected<'a>], by: Grouping) -> Split<'s, 'a> {
    let mut found: Split = BTreeMap::new();
    for &selected in issues {
        let labels = selected.row.ids("label_ids");
        let headings: Vec<Heading> = if by == Grouping::Label && labels.len() > 1 {
            labels
                .iter()
                .filter_map(|label| {
                    let mut one = selected.row.clone();
                    one.fields
                        .insert("label_ids".into(), Value::Ids(vec![*label]));
                    grouper.heading(by, &one)
                })
                .collect()
        } else {
            grouper.heading(by, selected.row).into_iter().collect()
        };
        for heading in headings {
            found
                .entry(heading.rank.clone())
                .or_insert_with(|| (heading, vec![]))
                .1
                .push(selected);
        }
    }
    found
}

fn measured(measure: Measure, found: &[&Selected], started: &HashMap<Uuid, i64>) -> f64 {
    match measure {
        Measure::Count => found.len() as f64,
        Measure::Estimate => found
            .iter()
            .filter_map(|s| s.row.get("estimate").and_then(Value::as_int))
            .sum::<i64>() as f64,
        Measure::LeadTime | Measure::CycleTime => {
            let days = found
                .iter()
                .filter(|s| s.kind == STATE_DONE)
                .filter_map(|s| {
                    let from = if measure == Measure::LeadTime {
                        s.row.int("created_at")
                    } else {
                        *started.get(&s.row.id)?
                    };
                    Some((s.since - from).max(0) as f64 / DAY_MS as f64)
                });
            median(days.collect())
        }
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => 0.0,
        _ if n % 2 == 1 => values[n / 2],
        _ => f64::midpoint(values[n / 2 - 1], values[n / 2]),
    }
}

/// How periods are cut for a history that long.
#[derive(Clone, Copy)]
enum Unit {
    Day,
    /// From Monday.
    Week,
    Month,
}

impl Unit {
    fn for_span(days: i64) -> Unit {
        match days {
            ..=31 => Unit::Day,
            32..=182 => Unit::Week,
            _ => Unit::Month,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Unit::Day => "day",
            Unit::Week => "week",
            Unit::Month => "month",
        }
    }

    /// The first day of the period holding `day`.
    fn start(self, day: i64) -> i64 {
        match self {
            Unit::Day => day,
            // 1970-01-01 was a Thursday.
            Unit::Week => day - (day + 3).rem_euclid(7),
            Unit::Month => model::month_start(day),
        }
    }

    fn next(self, start: i64) -> i64 {
        match self {
            Unit::Day => start + 1,
            Unit::Week => start + 7,
            // 32 days past the first always lands in the next month.
            Unit::Month => self.start(start + 32),
        }
    }
}

fn trend(found: &[&Selected], today: i64) -> (&'static str, Vec<Period>) {
    let day = |ms: i64| ms.div_euclid(DAY_MS);
    let created = found.iter().map(|s| day(s.row.int("created_at")));
    // No earlier than 1970: a row already stored may hold any number.
    let first = created.clone().min().unwrap_or(today).max(0).min(today);
    let unit = Unit::for_span(today - first + 1);
    let mut periods = BTreeMap::new();
    let mut at = unit.start(first);
    while at <= today {
        periods.insert(
            at,
            Period {
                start: at,
                created: 0,
                completed: 0,
            },
        );
        at = unit.next(at);
    }
    for made in created {
        if let Some(period) = periods.get_mut(&unit.start(made)) {
            period.created += 1;
        }
    }
    for done in found.iter().filter(|s| s.kind == STATE_DONE) {
        if let Some(period) = periods.get_mut(&unit.start(day(done.since))) {
            period.completed += 1;
        }
    }
    let skip = periods.len().saturating_sub(PERIODS);
    (unit.name(), periods.into_values().skip(skip).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_of_an_even_count_is_between_the_middle_two() {
        assert_eq!(median(vec![]), 0.0);
        assert_eq!(median(vec![3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(vec![4.0, 1.0, 3.0, 2.0]), 2.5);
    }

    #[test]
    fn periods_start_on_mondays_and_first_days() {
        // 2026-11-27 was a Friday, day 20784.
        assert_eq!(Unit::Week.start(20_784), 20_780);
        assert_eq!(Unit::Month.start(20_784), 20_758);
        assert_eq!(Unit::Month.next(20_758), 20_788);
    }

    /// Rows written before creation times were bounded are still in databases.
    #[test]
    fn a_stored_creation_time_far_outside_the_calendar_still_charts() {
        let rows: Vec<Row> = [-4_000_000_000_000_000, i64::MIN, i64::MAX]
            .into_iter()
            .map(|at| {
                let fields = Fields::from([("created_at".to_string(), Value::Int(at))]);
                Row::new(ModelKind::Issue, Uuid::nil(), fields)
            })
            .collect();
        let found: Vec<Selected> = rows
            .iter()
            .map(|row| Selected {
                row,
                kind: STATE_DONE,
                since: row.int("created_at"),
            })
            .collect();
        let found: Vec<&Selected> = found.iter().collect();
        let (unit, periods) = trend(&found, 20_805);
        assert_eq!((unit, periods.len()), ("month", PERIODS));
    }
}
