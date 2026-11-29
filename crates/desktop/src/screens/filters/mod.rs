//! Filters and display options: the view bar with its buttons, the filter bar (chips), filter/operator/value menus, the display popover and the
//! menu machinery shared with the context menu (`menus`) and bulk bar (`bulk_bar`).
//!
//!
//! Owns: menu state (`state`), rows (`entry`), mutations (`model_ops`), menu logic (`filter_menu`), key/action wiring
//! (`keymap_bindings`), rendering (`view_controls`, `menu_rows`, `layout`, `chips`, `filter_bar`, `display_popover`, `display_controls`).
//! Entry points: `FxState`, `Menu`, `Tracklet::render_menu_overlays`, `Tracklet::render_view_bar`,
//! `Tracklet::render_filter_bar`.
//! Depends on: `crate::view` prelude.
use super::*;

mod chips;
mod display_controls;
mod display_popover;
mod entry;
mod filter_bar;
mod filter_menu;
mod groups;
mod keymap_bindings;
mod layout;
mod menu_rows;
mod model_ops;
mod state;
mod view_controls;
mod view_dialog;

pub(crate) use entry::*;
pub use state::*;
