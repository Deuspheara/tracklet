//! Calendar helpers for the project / cycle screens (days since epoch <-> civil dates, ISO strings).
//! Owns: `days_from_civil`, `civil_from_days`, `iso_day`, `parse_day`.
//! Depends on: nothing (pure functions).

// --------------------------------------------------------------------------- dates
/// Days since the epoch of a civil date (Howard Hinnant's algorithm).
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Convert days since the Unix epoch to a civil `(year, month, day)`.
pub(crate) fn civil_from_days(d: i64) -> (i64, i64, i64) {
    let z = d + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, day)
}

/// Format days since the Unix epoch as `YYYY-MM-DD`.
pub(crate) fn iso_day(d: i64) -> String {
    let (y, m, day) = civil_from_days(d);
    format!("{y:04}-{m:02}-{day:02}")
}

/// Parse `YYYY-MM-DD` into days since the Unix epoch.
pub(crate) fn parse_day(s: &str) -> Option<i64> {
    let mut it = s.trim().split('-');
    let (y, m, d): (i64, i64, i64) = (
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    );
    ((1..=12).contains(&m) && (1..=31).contains(&d) && it.next().is_none())
        .then(|| days_from_civil(y, m, d))
}
