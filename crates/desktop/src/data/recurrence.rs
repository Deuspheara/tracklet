//! The cadences offered for recurring issues and how one is carried in a picker.
//! Owns: `CADENCES`, `cadence_value`, `cadence_of`.
//! Not allowed: rendering or mutation.
use model::*;

/// `(unit, every)` of the cadences offered.
pub const CADENCES: [(i64, i64); 7] = [
    (RECUR_DAY, 1),
    (RECUR_WEEK, 1),
    (RECUR_WEEK, 2),
    (RECUR_MONTH, 1),
    (RECUR_MONTH, 3),
    (RECUR_MONTH, 6),
    (RECUR_YEAR, 1),
];

pub fn cadence_value((unit, every): (i64, i64)) -> Value {
    Value::Int(unit * 1_000 + every)
}

/// The cadence a picker's value stands for; none for "does not repeat".
pub fn cadence_of(value: &Value) -> Option<(i64, i64)> {
    value.as_int().map(|v| (v / 1_000, v % 1_000))
}
