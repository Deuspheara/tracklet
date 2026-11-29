//! Wire types, codec and versioning. Pure: no IO, no async.
//!
//! Encoding: MessagePack with *named* fields so that fields can be added
//! (with `#[serde(default)]`) without breaking old peers. Frames are optionally
//! zstd-compressed (with a dictionary when both sides share one).
mod codec;
mod messages;

pub use codec::*;
pub use messages::*;

/// Bumped only on breaking wire changes. Additive changes keep the version.
pub const PROTOCOL_VERSION: u32 = 1;

#[cfg(test)]
mod tests;
