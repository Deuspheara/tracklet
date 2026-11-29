//! What differs between the desktop and the browser build, behind one interface: files,
//! background requests, the local database and the few things only a host can do.
//!
//! Owns: `native.rs` and `web.rs` (same names in both). The rest of the app calls these and
//! stays the same on both; a feature that cannot be one interface (file dialogs) has its own
//! `cfg` at its caller.
//! Not allowed: app logic, rendering.
#[cfg_attr(target_family = "wasm", path = "web.rs")]
#[cfg_attr(not(target_family = "wasm"), path = "native.rs")]
mod imp;

pub use imp::*;

/// Whether this is the browser build.
pub const WEB: bool = cfg!(target_family = "wasm");
