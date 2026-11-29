//! Shell: the strip across the top of the window, the app sidebar (navigation, favourites, teams, workspace switcher), its frame (resize, collapse) and the nav bar.
//!
//! Owns: sidebar rendering split into `sidebar` (layout), `active` (which row is lit), `nav_item`
//! (rows/labels/buttons), `more_menu`, `favorites`,
//! `team_folder`, `switcher` (workspace menu), `footer`, `views_section` (saved views), `entity_menu` (view/project context menu); `frame` (animated width + resize handle) and
//! `nav_bar` (the location bar: breadcrumbs, star, and what `page_actions` gives each page),
//! `title_bar` (sidebar toggle, back/forward, `tab_strip`).
//! Entry points: `Tracklet::render_title_bar`, `render_sidebar`, `render_sidebar_frame`,
//! `render_nav_bar`.
//! Depends on: `view::View`, `settings` (workspace menu), `empty_states` (connection pill).
use super::*;
pub(crate) use active::NavSpot;

mod active;
mod capture;
mod entity_menu;
mod favorites;
mod footer;
mod frame;
mod more_menu;
mod nav_bar;
mod nav_item;
mod page_actions;
mod rail;
mod sidebar;
mod switcher;
mod tab_strip;
mod team_folder;
mod title_bar;
mod views_section;

/// Horizontal inset of sidebar rows.
pub(super) const SIDE_X: f32 = 14.;
