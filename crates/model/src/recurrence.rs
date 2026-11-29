//! Recurring issues: the dates they fall on and the rules their rows must keep.
//! Owns: `RECUR_*`, `next_occurrence`, `cadence_label`, `broken_rule`.
use crate::meta::ModelKind;
use crate::value::{Fields, Value};

/// `RecurringIssue.unit`.
pub const RECUR_DAY: i64 = 0;
pub const RECUR_WEEK: i64 = 1;
pub const RECUR_MONTH: i64 = 2;
pub const RECUR_YEAR: i64 = 3;
/// Largest step between two occurrences, in units.
pub const MAX_EVERY: i64 = 365;

/// `(year, month, day)` of a day counted from 1970-01-01.
pub fn civil_date(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn day_of(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The first day of the month holding `day`.
pub fn month_start(day: i64) -> i64 {
    let (year, month, _) = civil_date(day);
    day_of(year, month, 1)
}

/// Days since 1970-01-01 of a real date written `YYYY-MM-DD`.
pub fn iso_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let mut next = |len: usize| {
        let part = parts.next().filter(|p| p.len() == len)?;
        part.bytes().all(|b| b.is_ascii_digit()).then_some(())?;
        part.parse::<i64>().ok()
    };
    let (year, month, day) = (next(4)?, next(2)?, next(2)?);
    if parts.next().is_some() || !(1..=12).contains(&month) || day < 1 {
        return None;
    }
    let found = day_of(year, month, day);
    // A day past the end of its month would land in the next one.
    (civil_date(found) == (year, month, day)).then_some(found)
}

/// The day `months` after `day`, on the same day of the month or its last one.
fn add_months(day: i64, months: i64) -> i64 {
    let (y, m, d) = civil_date(day);
    let total = y * 12 + (m - 1) + months;
    let (year, month) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let next = day_of(year + month / 12, month % 12 + 1, 1);
    let length = next - day_of(year, month, 1);
    day_of(year, month, d.min(length))
}

/// The first day after `after` on which a series starting at `anchor` falls. Counted from the
/// anchor, so a monthly series on the 31st comes back to the 31st after a shorter month.
pub fn next_occurrence(anchor: i64, unit: i64, every: i64, after: i64) -> i64 {
    let every = every.clamp(1, MAX_EVERY);
    if after < anchor {
        return anchor;
    }
    let (days, months) = match unit {
        RECUR_DAY => (every, 0),
        RECUR_WEEK => (every * 7, 0),
        RECUR_MONTH => (0, every),
        _ => (0, every * 12),
    };
    if days > 0 {
        return anchor + ((after - anchor) / days + 1) * days;
    }
    // A month is at most 31 days: start at a step surely not past the target.
    let mut n = ((after - anchor) / (31 * months)).max(0);
    loop {
        let at = add_months(anchor, n * months);
        if at > after {
            return at;
        }
        n += 1;
    }
}

/// "Every week", "Every 3 months".
pub fn cadence_label(unit: i64, every: i64) -> String {
    let word = match unit {
        RECUR_DAY => "day",
        RECUR_WEEK => "week",
        RECUR_MONTH => "month",
        _ => "year",
    };
    match every {
        1 => format!("Every {word}"),
        n => format!("Every {n} {word}s"),
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        for day in (-800..40_000).step_by(17) {
            let (y, m, d) = civil_date(day);
            assert_eq!(day_of(y, m, d), day);
        }
    }

    #[test]
    fn a_series_is_counted_from_its_anchor() {
        let jan31 = day_of(2027, 1, 31);
        let feb = next_occurrence(jan31, RECUR_MONTH, 1, jan31);
        assert_eq!(civil_date(feb), (2027, 2, 28));
        assert_eq!(
            civil_date(next_occurrence(jan31, RECUR_MONTH, 1, feb)),
            (2027, 3, 31)
        );
        assert_eq!(next_occurrence(100, RECUR_WEEK, 2, 100), 114);
        assert_eq!(next_occurrence(100, RECUR_WEEK, 2, 130), 142);
        assert_eq!(next_occurrence(100, RECUR_DAY, 1, 50), 100);
        let leap = day_of(2028, 2, 29);
        assert_eq!(
            civil_date(next_occurrence(leap, RECUR_YEAR, 1, leap)),
            (2029, 2, 28)
        );
        assert_eq!(cadence_label(RECUR_MONTH, 3), "Every 3 months");
    }
}
