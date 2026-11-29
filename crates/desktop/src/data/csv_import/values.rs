//! Reading date cells (text, priorities and estimates are `model::csv`).
//! Owns: `instant`.
//! Not allowed: knowledge of the workspace.
pub(super) use model::csv::{clean_line, clean_text, estimate, priority};

use crate::app::date_parse::{days_from_civil, days_in_month};

const DAY_MS: i64 = 86_400_000;

fn month_number(word: &str) -> Option<u32> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let head: String = word.chars().take(3).collect::<String>().to_lowercase();
    let known = word.chars().all(|c| c.is_ascii_alphabetic());
    let i = MONTHS.iter().position(|m| *m == head).filter(|_| known)?;
    Some(i as u32 + 1)
}

fn day_of(y: i64, m: u32, d: u32) -> Option<i64> {
    let real = (1970..=9999).contains(&y) && (1..=12).contains(&m);
    (real && d >= 1 && d <= days_in_month(y, m)).then(|| days_from_civil(y, m, d))
}

/// `12:34[:56[.789]]` as milliseconds into the day.
fn clock(s: &str) -> Option<i64> {
    let mut parts = s.splitn(3, ':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let secs: f64 = parts.next().map_or(Some(0.), |s| s.parse().ok())?;
    let sound = (0..24).contains(&h) && (0..60).contains(&m) && (0. ..61.).contains(&secs);
    sound.then(|| h * 3_600_000 + m * 60_000 + (secs * 1000.) as i64)
}

/// `Z`, `+02:00`, `+0200` or nothing, in milliseconds east of UTC.
fn offset(s: &str) -> Option<i64> {
    if s.is_empty() || s.eq_ignore_ascii_case("z") {
        return Some(0);
    }
    let sign = match s.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits: String = s[1..].chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let h: i64 = digits[..2].parse().ok()?;
    let m: i64 = digits[2..].parse().ok()?;
    Some(sign * (h * 3_600_000 + m * 60_000))
}

/// A date or date-time as Unix milliseconds (midnight UTC for a bare date), and the calendar
/// day written. Accepts ISO 8601, Linear's `Tue Mar 05 2024 14:23:10 GMT+0000 (…)`,
/// `Mar 5, 2024` and `5 Mar 2024`. Ambiguous numeric forms (`03/05/2024`) are refused.
pub(super) fn instant(s: &str) -> Option<(i64, i64)> {
    let s = s.trim();
    // ISO: 2024-03-05, 2024/03/05, with an optional time after `T` or a space.
    let (date, time) = match s.find(['T', ' ']) {
        Some(i) if s.starts_with(|c: char| c.is_ascii_digit()) && i >= 8 => {
            (&s[..i], Some(&s[i + 1..]))
        }
        _ => (s, None),
    };
    let numbers: Vec<&str> = date.split(['-', '/']).collect();
    if let [y, m, d] = numbers[..]
        && y.len() == 4
    {
        let day = day_of(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)?;
        let ms = match time.map(str::trim).filter(|t| !t.is_empty()) {
            None => 0,
            Some(t) => {
                let zone = t.find(['Z', 'z', '+', '-']).unwrap_or(t.len());
                clock(t[..zone].trim())? - offset(t[zone..].trim())?
            }
        };
        return Some((day * DAY_MS + ms, day));
    }
    // Words: [weekday] Mar 05 2024 [time] [GMT+0000 …], or 5 Mar 2024.
    let words: Vec<&str> = s.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    let at = words
        .iter()
        .position(|w| month_number(w).is_some_and(|_| w.len() >= 3))?;
    // A leading weekday can look like a month only if it is one ("Mar" is not a weekday).
    let month = month_number(words[at])?;
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<u32>().ok());
    let (d, year_at) = match number(at + 1) {
        Some(d) if d <= 31 => (d, at + 2),
        _ => (number(at.checked_sub(1)?)?, at + 1),
    };
    let day = day_of(i64::from(number(year_at)?), month, d)?;
    let mut ms = 0;
    if let Some(t) = words.get(year_at + 1).filter(|w| w.contains(':')) {
        ms = clock(t)?;
        if let Some(zone) = words.get(year_at + 2).and_then(|w| w.strip_prefix("GMT")) {
            ms -= offset(zone)?;
        }
    }
    Some((day * DAY_MS + ms, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_in_the_forms_exports_use() {
        let day = 20_253; // 2025-06-14
        let noon = day * DAY_MS + 12 * 3_600_000;
        for s in ["2025-06-14", "2025/06/14", "Jun 14, 2025", "14 June 2025"] {
            assert_eq!(instant(s), Some((day * DAY_MS, day)), "{s}");
        }
        for s in [
            "2025-06-14T12:00:00.000Z",
            "2025-06-14 12:00",
            "2025-06-14T14:00:00+02:00",
            "Sat Jun 14 2025 12:00:00 GMT+0000 (Coordinated Universal Time)",
            "Sat Jun 14 2025 10:00:00 GMT-0200",
        ] {
            assert_eq!(instant(s).map(|x| x.0), Some(noon), "{s}");
        }
        for bad in [
            "",
            "soon",
            "06/14/2025",
            "2025-13-01",
            "2025-02-30",
            "2025-06-14T99:00",
            "June 2025",
            "é2025-06-14 é",
        ] {
            assert_eq!(instant(bad), None, "{bad}");
        }
    }

    #[test]
    fn priorities_and_estimates() {
        assert_eq!(priority(" Urgent "), Some(1));
        assert_eq!(priority("No priority"), Some(0));
        assert_eq!(priority("whenever"), None);
        assert_eq!(estimate("3"), Some(3));
        assert_eq!(estimate("5.0"), Some(5));
        assert_eq!(estimate("XL"), Some(5));
        for bad in ["-1", "2.5", "many", "999999999999"] {
            assert_eq!(estimate(bad), None, "{bad}");
        }
    }

    #[test]
    fn cells_are_cleaned() {
        assert_eq!(clean_line(" a\r\nb\u{7}  c "), "a b c");
        assert_eq!(clean_text("a\r\nb\rc\u{1b}[31m\td\n\n"), "a\nb\nc[31m\td");
    }
}
