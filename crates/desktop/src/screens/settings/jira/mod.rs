//! Importing from Jira: the row and past imports on the Workspace page, and the dialog that
//! starts one (by API token or from Jira's CSV export).
//!
//! Owns: `JiraSettings` (`state`), the requests (`actions`) and the drawing (`view`).
//! Entry points: `render_jira_row`, `render_jira_runs`, `render_jira_dialog`, `open_jira_dialog`,
//! `load_jira_runs`.
mod actions;
mod state;
mod view;

pub use state::JiraSettings;
