//! When "remind me" can be asked for.
//! Owns: `reminder_choices`.
//! Not allowed: rendering or mutation.

const HOUR_MS: i64 = 3_600_000;

/// What is offered at `now` (ms), as `(label, when)`.
pub fn reminder_choices(now: i64) -> [(&'static str, i64); 5] {
    [
        ("In an hour", 1),
        ("Tomorrow", 24),
        ("Next week", 7 * 24),
        ("In two weeks", 14 * 24),
        ("In a month", 30 * 24),
    ]
    .map(|(label, hours)| (label, now + hours * HOUR_MS))
}
