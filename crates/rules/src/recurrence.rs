//! The dates a repeating issue falls on.
//! Owns: `RECUR_*`, `MAX_EVERY`, `next_occurrence`, `cadence_label`, `civil_date`, `iso_day`.
use crate::date::{add_months, civil_from_days, days_from_civil};

/// `RecurringIssue.unit`.
pub const RECUR_DAY: i64 = 0;
pub const RECUR_WEEK: i64 = 1;
pub const RECUR_MONTH: i64 = 2;
pub const RECUR_YEAR: i64 = 3;
/// Largest step between two occurrences, in units.
pub const MAX_EVERY: i64 = 365;

/// The calendar a series is counted in, years 0 to 9999. A stored or sent date outside it is read
/// as its nearest end, so counting up to it always ends.
const FIRST_DAY: i64 = -719_528;
const LAST_DAY: i64 = 2_932_896;

/// `(year, month, day)` of a day counted from 1970-01-01.
pub fn civil_date(day: i64) -> (i64, i64, i64) {
    let (y, m, d) = civil_from_days(day);
    (y, i64::from(m), i64::from(d))
}

fn day_of(year: i64, month: i64, day: i64) -> i64 {
    days_from_civil(year, month as u32, day as u32)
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

/// The first day after `after` on which a series starting at `anchor` falls. Counted from the
/// anchor, so a monthly series on the 31st comes back to the 31st after a shorter month.
pub fn next_occurrence(anchor: i64, unit: i64, every: i64, after: i64) -> i64 {
    let every = every.clamp(1, MAX_EVERY);
    let anchor = anchor.clamp(FIRST_DAY, LAST_DAY);
    // One day earlier than the calendar, so that the first day itself can still be next.
    let after = after.clamp(FIRST_DAY - 1, LAST_DAY);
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

    #[test]
    fn a_date_far_outside_the_calendar_still_answers() {
        let (done, answered) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let far = [i64::MIN, -1_000_000_000_000, 0, 1_000_000_000_000, i64::MAX];
            for unit in [RECUR_DAY, RECUR_WEEK, RECUR_MONTH, RECUR_YEAR] {
                for anchor in far {
                    for after in far {
                        next_occurrence(anchor, unit, 1, after);
                    }
                }
            }
            done.send(()).ok();
        });
        let limit = std::time::Duration::from_secs(20);
        assert!(answered.recv_timeout(limit).is_ok(), "no answer in time");
    }
}
