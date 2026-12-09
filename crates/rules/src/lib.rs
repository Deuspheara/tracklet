//! The product rules every app must agree on, written once (ADR 0036). Pure: no IO, no clock,
//! no interface, and nothing of ours beneath it.
//!
//! Each rule has its cases in `cases/*.json`, which any binding to another language runs too.
pub mod date;
mod inbox;
mod recurrence;
mod reminder;
mod snooze;

pub use inbox::*;
pub use recurrence::*;
pub use reminder::*;
pub use snooze::*;
