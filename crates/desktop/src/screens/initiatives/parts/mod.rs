//! Render helpers of the initiative screens: the list row, the project rows and updates of a
//! page, menus and dialogs.
//! Owns: module declarations. Entry points: the `render_*` methods of each file.
mod dialogs;
mod list_menus;
mod menus;
mod plan_menus;
mod projects;
mod row;
mod subs;
mod updates;
pub(super) use row::RowPlace;
