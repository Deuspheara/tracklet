//! Drawing of the insights panel: frame and header (`panel`), the selectors (`controls`), the
//! breakdown chart (`breakdown`), its table (`table`), the time series (`trend`) and how values
//! look (`look`).
//!
//! Owns: render helpers private to `screens::insights`.
use super::*;

mod breakdown;
mod controls;
mod look;
mod panel;
mod table;
mod trend;

pub(crate) use look::Look;

/// Horizontal padding of the panel's content (px).
const PAD: f32 = 16.;
