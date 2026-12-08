//! Recurring issues: the dates they fall on and the rules their rows must keep.
//! Owns: `broken_rule`. The dates themselves are `rules` (re-exported here).
use crate::meta::ModelKind;
use crate::value::{Fields, Value};
pub use rules::{
    MAX_EVERY, RECUR_DAY, RECUR_MONTH, RECUR_WEEK, RECUR_YEAR, cadence_label, civil_date, iso_day,
    month_start, next_occurrence,
};

/// What a recurring issue's row gets wrong, if anything.
pub fn broken_rule(kind: ModelKind, fields: &Fields) -> Option<&'static str> {
    if kind != ModelKind::RecurringIssue {
        return None;
    }
    let outside = |name: &str, range: std::ops::RangeInclusive<i64>| matches!(fields.get(name), Some(Value::Int(v)) if !range.contains(v));
    if outside("unit", RECUR_DAY..=RECUR_YEAR) {
        return Some("unknown recurrence unit");
    }
    if outside("every", 1..=MAX_EVERY) {
        return Some("a recurrence step must be 1..=365");
    }
    if matches!(fields.get("title"), Some(Value::Str(t)) if t.trim().is_empty() || t.chars().count() > crate::validate::MAX_TITLE)
    {
        return Some("a recurring issue needs a title");
    }
    None
}
