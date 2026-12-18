//! Created vs completed over time, in days, weeks or months depending on the span.
//!
//! Owns: `Unit`, `Period`, `Trend`, `trend`. Weeks start on Monday; at most `MAX_PERIODS` are
//! kept (the most recent), and what falls before them is counted as `earlier`.
//! Entry points: `trend(facts, today)`.
//! Not allowed: gpui or state.
use super::Fact;
use crate::app::date_parse::{civil_from_days, days_from_civil, weekday};
use crate::data::fmt_day;
use crate::i18n;
use model::STATE_DONE;

/// Most periods shown.
pub const MAX_PERIODS: usize = 26;
const DAY_MS: i64 = 86_400_000;

/// Width of one period.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Day,
    Week,
    Month,
}

impl Unit {
    pub fn name(self) -> &'static str {
        match self {
            Unit::Day => i18n::t(i18n::MAC_INSIGHTS_UNIT_DAY),
            Unit::Week => i18n::t(i18n::MAC_INSIGHTS_UNIT_WEEK),
            Unit::Month => i18n::t(i18n::MAC_INSIGHTS_UNIT_MONTH),
        }
    }
    /// First day of the period holding `day`.
    fn start(self, day: i64) -> i64 {
        match self {
            Unit::Day => day,
            Unit::Week => day - i64::from(weekday(day)),
            Unit::Month => {
                let (y, m, _) = civil_from_days(day);
                days_from_civil(y, m, 1)
            }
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
    /// Name of the period starting on `day`.
    pub fn label(self, day: i64) -> String {
        match self {
            Unit::Day => fmt_day(day),
            Unit::Week => i18n::fill(i18n::t(i18n::MAC_INSIGHTS_WEEK_OF), "date", fmt_day(day)),
            Unit::Month => {
                let (y, m, _) = civil_from_days(day);
                format!("{} {y}", crate::data::month_short(m as usize))
            }
        }
    }
}

/// Issues created and completed within one period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Period {
    /// First day (days since the epoch).
    pub start: i64,
    pub created: usize,
    pub completed: usize,
}

/// The time series of a set of issues.
#[derive(Clone, Debug, PartialEq)]
pub struct Trend {
    pub unit: Unit,
    /// Oldest first, without holes; empty when there are no issues.
    pub periods: Vec<Period>,
    /// Totals within the periods shown.
    pub created: usize,
    pub completed: usize,
    /// Creations and completions older than the first period.
    pub earlier: usize,
    /// Done issues without a recorded completion date.
    pub undated: usize,
}

/// Created and completed issues per period up to `today`.
pub fn trend(facts: &[Fact], today: i64) -> Trend {
    // No earlier than 1970 and no later than tomorrow: a row already stored may hold any number,
    // and the periods are walked from the earliest date to the latest.
    let day = |ms: i64| ms.div_euclid(DAY_MS).clamp(0, today.max(0) + 1);
    let dates = || {
        facts
            .iter()
            .flat_map(|f| [Some(day(f.created)), f.done.map(day)])
            .flatten()
    };
    let undated = facts
        .iter()
        .filter(|f| f.kind == STATE_DONE && f.done.is_none())
        .count();
    let mut out = Trend {
        unit: Unit::Day,
        periods: vec![],
        created: 0,
        completed: 0,
        earlier: 0,
        undated,
    };
    let (Some(first), Some(latest)) = (dates().min(), dates().max()) else {
        return out;
    };
    let last = latest.max(today);
    let span = last - first;
    out.unit = match span {
        0..=30 => Unit::Day,
        31..=181 => Unit::Week,
        _ => Unit::Month,
    };
    let unit = out.unit;
    // A single busy day still reads as a series.
    let mut at = unit.start(first.min(if unit == Unit::Day { last - 6 } else { last }));
    let mut starts = vec![];
    while at <= last {
        starts.push(at);
        at = unit.next(at);
    }
    let skip = starts.len().saturating_sub(MAX_PERIODS);
    out.periods = starts[skip..]
        .iter()
        .map(|s| Period {
            start: *s,
            created: 0,
            completed: 0,
        })
        .collect();
    let from = out.periods[0].start;
    for f in facts {
        for (at, completed) in [(Some(day(f.created)), false), (f.done.map(day), true)] {
            let Some(at) = at else { continue };
            if at < from {
                out.earlier += 1;
                continue;
            }
            let i = out.periods.partition_point(|p| p.start <= at) - 1;
            if completed {
                out.periods[i].completed += 1;
                out.completed += 1;
            } else {
                out.periods[i].created += 1;
                out.created += 1;
            }
        }
    }
    out
}
