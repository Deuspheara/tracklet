//! Dev/test harness: offscreen capture, clip recording, scroll bench, frame stats, fixtures.
//!
//! Owns: `capture/` (`--capture`), `record/` (`--record`, interaction states), `bench/`
//! (`--bench-scroll`), `frames.rs` (frame-time ring), `fixtures/` (deterministic workspaces).
//! Entry points: `capture::parse|run`, `bench::parse|run`, `fixtures::build`.
//! Not allowed: imported by screens, except `frames` (debug panel) and the capture helpers used by
//! the auth screens.
#[cfg(not(target_family = "wasm"))]
pub mod bench;
#[cfg(not(target_family = "wasm"))]
pub mod capture;
#[cfg(not(target_family = "wasm"))]
pub mod fixtures;
pub mod frames;
#[cfg(not(target_family = "wasm"))]
pub mod record;
