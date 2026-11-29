//! Day arithmetic and the type-to-parse date grammar of the due-date picker.
//!
//! Lives in `app/state` so actions and screens share it.
//!
//! Owns: `month_of`, `civil_from_days`, `days_from_civil`, `weekday`, `days_in_month`, `month_name`, `parse_date`.
//! Entry points: `parse_date(text, today)` -> day number (days since the Unix epoch).
//! Not allowed: gpui, state; everything here is pure so it is unit tested without a window.

/// (year, month 1..=12, day 1..=31) of a day number (Howard Hinnant's civil-from-days).
pub(crate) fn civil_from_days(d: i64) -> (i64, u32, u32) {
    let z = d + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, day)
}

/// Day number of a civil date (inverse of `civil_from_days`).
pub(crate) fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(if m > 2 { m - 3 } else { m + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Month holding day `d`: (year, month, blank cells before day 1 in a Monday-first grid, days in month, day of month).
pub(crate) fn month_of(d: i64) -> (i64, u32, u32, u32, u32) {
    let (y, m, day) = civil_from_days(d);
    let lead = weekday(days_from_civil(y, m, 1));
    (y, m, lead, days_in_month(y, m), day)
}

/// Weekday of a day number, Monday = 0 .. Sunday = 6.
pub(crate) fn weekday(d: i64) -> u32 {
    (d + 3).rem_euclid(7) as u32
}

/// Number of days in a month.
pub(crate) fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Capitalised month name ("December").
pub(crate) fn month_name(m: u32) -> String {
    let n = MONTHS[(m.clamp(1, 12) - 1) as usize];
    format!("{}{}", n[..1].to_uppercase(), &n[1..])
}

/// A prefix of at least 3 letters of a full name ("dec", "decem", "december").
fn match_name(word: &str, names: &[&str]) -> Option<usize> {
    if word.len() < 3 {
        return None;
    }
    names.iter().position(|n| n.starts_with(word))
}

/// Add `n` months, clamping the day to the target month's length.
pub(crate) fn add_months(d: i64, n: i64) -> i64 {
    let (y, m, day) = civil_from_days(d);
    let idx = y * 12 + i64::from(m) - 1 + n;
    let (ny, nm) = (idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32);
    days_from_civil(ny, nm, day.min(days_in_month(ny, nm)))
}

/// The next `m`/`day` on or after `today` (this year, else next), if it exists in the calendar.
fn next_occurrence(today: i64, m: u32, day: u32) -> Option<i64> {
    let (y, ..) = civil_from_days(today);
    // Up to the next leap day: 29 feb may be four years away.
    (y..=y + 4).find_map(|yy| {
        (day >= 1 && day <= days_in_month(yy, m))
            .then(|| days_from_civil(yy, m, day))
            .filter(|d| *d >= today)
    })
}

/// Parse the picker's search text into a day number relative to `today`.
///
/// Understands `today`, `tomorrow`, `yesterday`, weekdays (`fri`: the coming one, never today),
/// `next week`, `next month`, `eom`, `in 3 days`, `+2w`, `3d`, `12 dec`, `dec 12`, `12 dec 2027`
/// and `2026-12-12`. Returns `None` for anything else.
pub(crate) fn parse_date(input: &str, today: i64) -> Option<i64> {
    let s = input.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    let words: Vec<&str> = s
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .collect();
    match words.as_slice() {
        ["today"] | ["tod"] => return Some(today),
        ["tomorrow"] | ["tmr"] | ["tom"] => return Some(today + 1),
        ["yesterday"] => return Some(today - 1),
        ["next", "week"] => return Some(today + 7),
        ["next", "month"] => return Some(add_months(today, 1)),
        ["eom"] | ["end", "of", "month"] => {
            let (y, m, _) = civil_from_days(today);
            return Some(days_from_civil(y, m, days_in_month(y, m)));
        }
        _ => {}
    }
    // Relative offsets: "in 3 days", "+2w", "3d".
    let rel = match words.as_slice() {
        ["in", n, unit] => Some((n.to_string(), unit.to_string())),
        [one] => {
            let t = one.trim_start_matches('+');
            let split = t.find(|c: char| !c.is_ascii_digit())?;
            (split > 0).then(|| (t[..split].to_string(), t[split..].to_string()))
        }
        [n, unit] if n.chars().all(|c| c.is_ascii_digit()) && !unit.is_empty() => {
            Some((n.to_string(), unit.to_string()))
        }
        _ => None,
    };
    if let Some((n, unit)) = rel
        && let Ok(n) = n.parse::<i64>()
    {
        match unit.as_str() {
            "d" | "day" | "days" => return Some(today + n),
            "w" | "wk" | "week" | "weeks" => return Some(today + 7 * n),
            "m" | "mo" | "month" | "months" => return Some(add_months(today, n)),
            _ => {}
        }
    }
    // ISO date.
    if let [one] = words.as_slice() {
        let parts: Vec<&str> = one.split('-').collect();
        if let [y, m, d] = parts.as_slice()
            && let (Ok(y), Ok(m), Ok(d)) = (y.parse::<i64>(), m.parse::<u32>(), d.parse::<u32>())
            && (1..=12).contains(&m)
            && d >= 1
            && d <= days_in_month(y, m)
        {
            return Some(days_from_civil(y, m, d));
        }
        // A bare weekday: the coming one.
        if let Some(w) = match_name(one, &WEEKDAYS) {
            let delta = (w as i64 - i64::from(weekday(today))).rem_euclid(7);
            return Some(today + if delta == 0 { 7 } else { delta });
        }
    }
    // "next fri": that weekday of the next calendar week (weeks start on Monday).
    if let ["next", w] = words.as_slice()
        && let Some(w) = match_name(w, &WEEKDAYS)
    {
        let next_monday = today - i64::from(weekday(today)) + 7;
        return Some(next_monday + w as i64);
    }
    // "12 dec [2027]" / "dec 12 [2027]".
    let (day, month, year) = match words.as_slice() {
        [d, mo] | [d, mo, _] if d.chars().all(|c| c.is_ascii_digit()) => (
            d.parse::<u32>().ok()?,
            match_name(mo, &MONTHS)?,
            words.get(2).and_then(|y| y.parse::<i64>().ok()),
        ),
        [mo, d] | [mo, d, _] if d.chars().all(|c| c.is_ascii_digit()) => (
            d.parse::<u32>().ok()?,
            match_name(mo, &MONTHS)?,
            words.get(2).and_then(|y| y.parse::<i64>().ok()),
        ),
        _ => return None,
    };
    let m = month as u32 + 1;
    match year {
        Some(y) => (day >= 1 && day <= days_in_month(y, m)).then(|| days_from_civil(y, m, day)),
        None => next_occurrence(today, m, day),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday 2026-11-27.
    fn today() -> i64 {
        days_from_civil(2026, 11, 27)
    }

    #[test]
    fn civil_round_trips_and_weekday_is_monday_based() {
        for d in [-800, 0, 1, 59, 60, 365, 11_000, 20_600, 50_000] {
            let (y, m, dd) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(weekday(0), 3, "1970-01-01 was a Thursday");
        assert_eq!(weekday(today()), 4);
    }

    #[test]
    fn month_lengths_handle_leap_years() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2026, 11), 30);
    }

    #[test]
    fn parse_keywords() {
        let t = today();
        assert_eq!(parse_date("today", t), Some(t));
        assert_eq!(parse_date("  Tomorrow ", t), Some(t + 1));
        assert_eq!(parse_date("next week", t), Some(t + 7));
        assert_eq!(
            parse_date("next month", t),
            Some(days_from_civil(2026, 12, 27))
        );
        assert_eq!(parse_date("eom", t), Some(days_from_civil(2026, 11, 30)));
        assert_eq!(parse_date("blah", t), None);
        assert_eq!(parse_date("", t), None);
    }

    #[test]
    fn parse_weekdays_picks_the_coming_one() {
        let t = today(); // Friday
        assert_eq!(parse_date("mon", t), Some(t + 3));
        assert_eq!(parse_date("fri", t), Some(t + 7));
        assert_eq!(parse_date("sat", t), Some(t + 1));
        assert_eq!(parse_date("thursday", t), Some(t + 6));
        assert_eq!(parse_date("xyz", t), None);
        assert_eq!(parse_date("next mon", t), Some(t + 3));
        assert_eq!(parse_date("next fri", t), Some(t + 7));
    }

    #[test]
    fn parse_relative_offsets() {
        let t = today();
        assert_eq!(parse_date("in 3 days", t), Some(t + 3));
        assert_eq!(parse_date("2w", t), Some(t + 14));
        assert_eq!(parse_date("+5d", t), Some(t + 5));
        assert_eq!(parse_date("3 weeks", t), Some(t + 21));
        assert_eq!(
            parse_date("2 months", t),
            Some(days_from_civil(2027, 1, 27))
        );
    }

    #[test]
    fn parse_calendar_dates() {
        let t = today();
        assert_eq!(parse_date("12 dec", t), Some(days_from_civil(2026, 12, 12)));
        assert_eq!(parse_date("dec 12", t), Some(days_from_civil(2026, 12, 12)));
        // Already past this year: next year.
        assert_eq!(parse_date("3 mar", t), Some(days_from_civil(2027, 3, 3)));
        assert_eq!(
            parse_date("12 december 2030", t),
            Some(days_from_civil(2030, 12, 12))
        );
        assert_eq!(
            parse_date("2027-02-03", t),
            Some(days_from_civil(2027, 2, 3))
        );
        assert_eq!(parse_date("31 nov", t), None);
        assert_eq!(parse_date("2027-02-30", t), None);
        assert_eq!(parse_date("29 feb", t), Some(days_from_civil(2028, 2, 29)));
    }

    #[test]
    fn add_months_clamps_the_day() {
        let jan31 = days_from_civil(2027, 1, 31);
        assert_eq!(add_months(jan31, 1), days_from_civil(2027, 2, 28));
        assert_eq!(add_months(jan31, -2), days_from_civil(2026, 11, 30));
    }
}
