//! How long a notification or a triage item may be put off.
//! Owns: `inbox_snooze_choices`, `TRIAGE_SNOOZE_DAYS`.

use crate::date::weekday;

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;

/// What the inbox offers at `now` (ms), as `(label, until)`. `utc_offset` says how far ahead of
/// UTC (ms) the reader's clock is at a given instant.
pub fn inbox_snooze_choices(now: i64, utc_offset: impl Fn(i64) -> i64) -> [(&'static str, i64); 4] {
    [
        ("Later today", now + 3 * HOUR_MS),
        ("Tomorrow", now + DAY_MS),
        ("This weekend", weekend(now, utc_offset)),
        ("Next week", now + 7 * DAY_MS),
    ]
}

/// The next Saturday at 09:00 on the reader's clock; on a Saturday or Sunday, the following one.
fn weekend(now: i64, utc_offset: impl Fn(i64) -> i64) -> i64 {
    let today = (now + utc_offset(now)).div_euclid(DAY_MS);
    let weekday = i64::from(weekday(today));
    let ahead = if weekday < 5 {
        5 - weekday
    } else {
        12 - weekday
    };
    let wall = (today + ahead) * DAY_MS + 9 * HOUR_MS;
    // The offset of that morning, which a clock change may set apart from today's.
    wall - utc_offset(wall - utc_offset(now))
}

/// What triage offers, as `(days, label)`.
pub const TRIAGE_SNOOZE_DAYS: [(i64, &str); 4] = [
    (1, "Tomorrow"),
    (3, "3 days"),
    (7, "A week"),
    (30, "A month"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::days_from_civil;

    fn at(month: u32, day: u32, hour: i64) -> i64 {
        days_from_civil(2027, month, day) * DAY_MS + hour * HOUR_MS
    }

    #[test]
    fn the_weekend_keeps_its_hour_across_a_clock_change() {
        // Paris: UTC+1, then UTC+2 from Sunday 28 March 2027, 01:00 UTC.
        let paris = |utc: i64| HOUR_MS * if utc < at(3, 28, 1) { 1 } else { 2 };
        // Saturday 27 March: the following Saturday is in summer time, 09:00 is 07:00 UTC.
        assert_eq!(weekend(at(3, 27, 12), paris), at(4, 3, 7));
        // Monday 22 March: the coming Saturday is still in winter time.
        assert_eq!(weekend(at(3, 22, 12), paris), at(3, 27, 8));
    }
}
