//! Empty, offline and connection states.
//!
//! * [`empty_block`]: the shared centred pattern (64 px own line art in `text_quaternary`, title,
//!   body, actions) used by every list-like screen.
//! * [`ConnState`]: the connection model behind the sidebar-footer indicator and the offline banner.
//!
//! Owns: `illustrations`, `block`, `connection`, `copy`, `capture_routes`.
//! Entry points: `empty_block`, `cta`, `secondary`, `column_empty`, `Art`; `connection::ConnState` stays module-private.
//! Depends on: `ui` buttons; `search::SearchTab` (capture routes only).
use super::*;

mod block;
mod capture_routes;
mod connection;
mod copy;
mod illustrations;

pub(crate) use block::{column_empty, cta, empty_block, secondary};
pub(crate) use illustrations::Art;
