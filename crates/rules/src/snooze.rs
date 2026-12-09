//! How long a notification or a triage item may be put off.
//! Owns: `inbox_snooze_choices`, `TRIAGE_SNOOZE_DAYS`.

const HOUR_MS: i64 = 3_600_000;

/// What the inbox offers at `now` (ms), as `(label, until)`.
pub fn inbox_snooze_choices(now: i64) -> [(&'static str, i64); 4] {
    [
        ("Later today", 3),
        ("Tomorrow", 24),
        ("This weekend", 4 * 24),
        ("Next week", 7 * 24),
    ]
    .map(|(label, hours)| (label, now + hours * HOUR_MS))
}

/// What triage offers, as `(days, label)`.
pub const TRIAGE_SNOOZE_DAYS: [(i64, &str); 4] = [
    (1, "Tomorrow"),
    (3, "3 days"),
    (7, "A week"),
    (30, "A month"),
];
