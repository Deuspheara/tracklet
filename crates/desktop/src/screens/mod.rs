//! Rendering, one folder per screen (shell, team_list, board, inbox, issue_detail, settings, ...), plus
//! `root_view` (window layout, actions, overlay layers) and `shared` (row data, drag payloads, modal frame).
//! Long lists use `uniform_list`; everything reads from the object pool.
//!
//! Owns: module declarations and the re-exports screens use through `super::*`.
//! Entry points: `root_view` (`impl Render for Tracklet`).
//! Depends on: `app` (state, actions), `data` (lookups), `ui` (widgets).
pub(crate) mod agent;
mod archive;
pub(crate) mod auth;
pub(crate) mod board;
mod bulk_bar;
mod create_issue;
mod cycles;
mod dashboards;
mod debug_panel;
mod documents;
mod drafts;
mod empty_states;
pub(crate) mod filters;
mod gallery;
mod help;
mod import;
mod inbox;
mod initiatives;
mod insights;
mod issue_detail;
mod menus;
mod my_issues;
mod palette;
mod peek;
mod pickers;
mod project_detail;
pub(crate) mod projects;
mod pulse;
mod root_view;
mod search;
pub(crate) mod settings;
pub(crate) mod shared;
mod shell;
mod team_list;
mod toasts;
mod triage;
mod views;

use crate::app::*;
use crate::data::View;
use crate::data::*;
pub use agent::AgentUi;
#[cfg(test)]
pub(crate) use archive::ArchiveEntry;
pub use board::BoardState;
pub(crate) use board::{CardData, CardProps};
pub(crate) use bulk_bar::BULK_CLEARANCE;
pub use dashboards::DashUi;
#[cfg(test)]
pub(crate) use dashboards::TileData;
pub use filters::FxState;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, Hsla, IntoElement, MouseButton,
    ParentElement, Render, Styled, Window, deferred, div, prelude::*, px,
};
pub use help::{HelpPage, HelpUi};
#[cfg(test)]
pub use inbox::{ActorPick, InboxFilters};
pub use inbox::{FilterDim, InboxMenu, InboxUi};
pub(crate) use initiatives::InitDlg;
pub use initiatives::InitiativesUi;
#[cfg(test)]
pub(crate) use initiatives::{InitGroup, InitMenu, InitTab};
pub use insights::InsightsState;
pub(crate) use insights::{InsightsChoice, InsightsTab};
pub(crate) use menus::CtxAct;
use model::*;
pub use my_issues::{MyIssuesUi, MyTab};
pub use projects::ProjUi;
pub use root_view::PageMotion;
#[cfg(test)]
pub(crate) use search::Hit;
pub use search::SearchUi;
pub(crate) use settings::{beta_updates_wanted, crash_reports_wanted, global_shortcut_wanted};
pub use team_list::ListUi;
pub(crate) use ui::Pressable as _;
pub(crate) use ui::ScrollbarExt as _;
use ui::*;
use uuid::Uuid;

pub use shared::drag::DragIssue;
pub(crate) use shared::drag::Ghost;
pub use shared::exit::ExitState;
pub use shared::reveal::ListReveal;
pub(crate) use shared::row_data::{PROJECT_ICONS, RowData, header_color};
#[cfg(test)]
pub(crate) use shell::NavSpot;
