//! The wall clock, read in one place.
//!
//! Owns: `now_ms`, `now_secs` (the system time since the epoch; 0 if the clock is before it).
//! Must not: be used where a test must control time (use the engine's `Clock` there).

/// The time, in ms since the epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The time, in seconds since the epoch.
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
