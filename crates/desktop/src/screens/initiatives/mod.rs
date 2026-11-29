//! Initiatives screens: the list of initiatives and the page of one (its projects, rolled-up
//! progress and status updates).
//!
//! Owns: the module surface (`InitiativesUi`). Screen behaviour is in `actions`, the pages in
//! `list` and `detail`, menus and dialogs in `parts`, capture states in `capture`.
//! Entry points: `Tracklet::render_initiatives`, `Tracklet::render_initiative_detail`.
//! Depends on: `app/actions/initiatives.rs` (mutations), `data/initiatives.rs` (rows).
mod actions;
mod arrange;
mod capture;
mod detail;
mod list;
mod parts;
mod state;

use super::*;
use crate::data::InitiativeRow;
pub use state::InitiativesUi;
pub(crate) use state::{InitDlg, InitGroup, InitMenu, InitTab};
