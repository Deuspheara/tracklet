//! Display formatting helpers: names for kinds/priorities, update health, wall clock, day and
//! relative-time strings.
//! Owns: `kind_name`, `priority_name`, their shown forms, `health_from_i64`, `health_to_i64`, `display_now_ms`,
//! `today`, `fmt_day`, `ago`.
//! Entry points: `today`, `fmt_day`, `ago`.
use crate::i18n;
use model::{RECUR_DAY, RECUR_MONTH, RECUR_WEEK};
use ui::Health;

pub fn kind_name(k: i64) -> &'static str {
    ["Backlog", "Todo", "In Progress", "Done", "Canceled"]
        .get(k as usize)
        .copied()
        .unwrap_or("Status")
}
pub fn priority_name(p: i64) -> &'static str {
    ["No priority", "Urgent", "High", "Medium", "Low"]
        .get(p as usize)
        .copied()
        .unwrap_or("No priority")
}

/// What a history entry calls the field it changed, as a sentence names it ("the priority").
pub fn history_field(field: &str) -> String {
    let named = match field {
        "title" => i18n::MAC_ISSUES_WHAT_TITLE,
        "state_id" => i18n::FEED_WHAT_STATUS,
        "project_id" => i18n::FEED_WHAT_PROJECT,
        "cycle_id" => i18n::FEED_WHAT_CYCLE,
        "parent_id" => i18n::FEED_WHAT_PARENT,
        "due_date" => i18n::FEED_WHAT_DUE_DATE,
        "delegate_agent_id" => i18n::FEED_WHAT_DELEGATE,
        "priority" => i18n::FEED_WHAT_PRIORITY,
        "estimate" => i18n::FEED_WHAT_ESTIMATE,
        "milestone" | "milestone_id" => i18n::FEED_WHAT_MILESTONE,
        other => return other.trim_end_matches("_id").replace('_', " "),
    };
    i18n::t(named).into()
}

/// The short name of a month, 1 to 12.
pub fn month_short(month: usize) -> &'static str {
    const MONTHS: [i18n::Msg; 12] = [
        i18n::MAC_DATA_JAN,
        i18n::MAC_DATA_FEB,
        i18n::MAC_DATA_MAR,
        i18n::MAC_DATA_APR,
        i18n::MAC_DATA_MAY,
        i18n::MAC_DATA_JUN,
        i18n::MAC_DATA_JUL,
        i18n::MAC_DATA_AUG,
        i18n::MAC_DATA_SEP,
        i18n::MAC_DATA_OCT,
        i18n::MAC_DATA_NOV,
        i18n::MAC_DATA_DEC,
    ];
    i18n::t(MONTHS[month - 1])
}

/// `month_name` as the reader's language says it (`month` counts from 1).
pub fn month_long(month: u32) -> &'static str {
    const MONTHS: [i18n::Msg; 12] = [
        i18n::MAC_DATA_JANUARY,
        i18n::MAC_DATA_FEBRUARY,
        i18n::MAC_DATA_MARCH,
        i18n::MAC_DATA_APRIL,
        i18n::MAC_DATA_MAY_LONG,
        i18n::MAC_DATA_JUNE,
        i18n::MAC_DATA_JULY,
        i18n::MAC_DATA_AUGUST,
        i18n::MAC_DATA_SEPTEMBER,
        i18n::MAC_DATA_OCTOBER,
        i18n::MAC_DATA_NOVEMBER,
        i18n::MAC_DATA_DECEMBER,
    ];
    i18n::t(MONTHS[(month.clamp(1, 12) - 1) as usize])
}

/// `kind_name` as the reader's language says it; `kind_name` itself is what links and files hold.
pub fn kind_label(k: i64) -> &'static str {
    [
        i18n::MAC_SHELL_BACKLOG,
        i18n::MAC_SHELL_TODO,
        i18n::MAC_SHELL_IN_PROGRESS,
        i18n::MAC_SHELL_DONE,
        i18n::MAC_SHELL_CANCELED,
    ]
    .get(k as usize)
    .map_or_else(|| i18n::t(i18n::MAC_SHELL_STATUS), |m| i18n::t(*m))
}
/// `priority_name` as the reader's language says it.
pub fn priority_label(p: i64) -> &'static str {
    [
        i18n::MAC_SHELL_NO_PRIORITY,
        i18n::MAC_SHELL_URGENT,
        i18n::MAC_SHELL_HIGH,
        i18n::MAC_SHELL_MEDIUM,
        i18n::MAC_SHELL_LOW,
    ]
    .get(p as usize)
    .map_or_else(|| i18n::t(i18n::MAC_SHELL_NO_PRIORITY), |m| i18n::t(*m))
}

/// Health stored on a project or initiative update (0 on track, 1 at risk, 2 off track).
pub fn health_from_i64(v: i64) -> Health {
    match v {
        1 => Health::AtRisk,
        2 => Health::OffTrack,
        _ => Health::OnTrack,
    }
}

/// Inverse of [`health_from_i64`].
pub fn health_to_i64(h: Health) -> i64 {
    match h {
        Health::OnTrack => 0,
        Health::AtRisk => 1,
        Health::OffTrack => 2,
    }
}

/// Wall clock for display purposes. `TRACKLET_FIXED_NOW_MS` freezes it (capture fixtures).
pub fn display_now_ms() -> i64 {
    static FIXED: std::sync::OnceLock<Option<i64>> = std::sync::OnceLock::new();
    FIXED
        .get_or_init(|| {
            std::env::var("TRACKLET_FIXED_NOW_MS")
                .ok()
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or_else(sync_client::runtime::now_ms)
}

/// Today as days since the Unix epoch (cycles and due dates use day numbers).
pub fn today() -> i64 {
    (display_now_ms() / 86_400_000).max(0)
}

pub fn fmt_day(d: i64) -> String {
    // civil-from-days (Howard Hinnant)
    let z = d + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let month = month_short(m as usize);
    let said = i18n::fill(i18n::t(i18n::MAC_DATA_DAY_MONTH), "month", month);
    i18n::fill(&said, "day", day)
}

pub fn ago(ms: i64) -> String {
    let d = (display_now_ms() - ms).max(0) / 1000;
    match d {
        0..=59 => i18n::t(i18n::MAC_DATA_NOW).into(),
        60..=3599 => i18n::fill(i18n::t(i18n::MAC_DATA_MINUTES), "n", d / 60),
        3600..=86_399 => i18n::fill(i18n::t(i18n::MAC_DATA_HOURS), "n", d / 3600),
        _ => i18n::fill(i18n::t(i18n::MAC_DATA_DAYS), "n", d / 86_400),
    }
}

/// The day (since 1970) of a `YYYY-MM-DD` date, `None` for anything else.
pub fn parse_iso_day(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [
        31,
        28 + i64::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if y < 1970 || !(1..=12).contains(&m) || d < 1 || d > days[m as usize - 1] {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// `model::cadence_label` as the reader's language says it.
pub fn cadence_text(unit: i64, every: i64) -> String {
    let (one, many) = match unit {
        RECUR_DAY => (i18n::MAC_DATA_EVERY_DAY, i18n::MAC_DATA_EVERY_NDAYS),
        RECUR_WEEK => (i18n::MAC_DATA_EVERY_WEEK, i18n::MAC_DATA_EVERY_NWEEKS),
        RECUR_MONTH => (i18n::MAC_DATA_EVERY_MONTH, i18n::MAC_DATA_EVERY_NMONTHS),
        _ => (i18n::MAC_DATA_EVERY_YEAR, i18n::MAC_DATA_EVERY_NYEARS),
    };
    match every {
        1 => i18n::t(one).to_string(),
        n => i18n::fill(i18n::t(many), "n", n),
    }
}

/// The shown form of a label of `model::reminder_choices`.
pub fn reminder_label(label: &str) -> &str {
    match label {
        "In an hour" => i18n::t(i18n::MAC_DATA_IN_AN_HOUR),
        "Tomorrow" => i18n::t(i18n::MAC_DATA_TOMORROW),
        "Next week" => i18n::t(i18n::MAC_DATA_NEXT_WEEK),
        "In two weeks" => i18n::t(i18n::MAC_DATA_IN_TWO_WEEKS),
        "In a month" => i18n::t(i18n::MAC_DATA_IN_AMONTH),
        other => other,
    }
}
