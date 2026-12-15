//! Pieces shared by several screens: drag payloads, row data, view titles, modal frame,
//! reaction chips, comment anchors, inline property editing, and what the agent screen and the
//! agent actions page both say, ask and load.
//!
//! Owns: re-exports of the shared submodules.
//! Entry points: `RowData`, `DragIssue`, `Ghost`, `header_color`.
//! Depends on: `data`, `app`.
pub(crate) mod agent_words;
pub(crate) mod approval;
pub(crate) mod comment_anchor;
pub(crate) mod cull;
pub(crate) mod drag;
pub(crate) mod due;
pub(crate) mod exit;
pub(crate) mod inline_edit;
pub(crate) mod layout_probe;
pub(crate) mod link_previews;
pub(crate) mod list_height;
pub(crate) mod modal;
pub(crate) mod pick_tile;
pub(crate) mod popover;
pub(crate) mod presence;
pub(crate) mod reactions;
pub(crate) mod remote;
pub(crate) mod reveal;
pub(crate) mod row_data;
pub(crate) mod row_flash;
pub(crate) mod status_time;
pub(crate) mod team_badge;
pub(crate) mod titles;

use super::*;
