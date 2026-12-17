//! Side-effect adapters: HTTP account client, attachments upload/cache, desktop notifications, deep links,
//! OS open requests, app bundle and launch settings, persisted window state.
//!
//! Owns: `agent` (starting a coding agent), `api_client`, `api_admin`, `api_ai`, `api_chats`, `api_github`, `api_imports`, `api_webhooks`, `app_grant` (browser sign-in), `global_hotkey`, `attach/`,
//! `notify/`, `deep_link`, `open_requests`, `bundle`,
//! `launch_config`, `link_previews` (link preview cards' data), `list_prefs`, `window_state`, `server_url`, `session_store`, `tls`, `paths`
//! (user directories), `updater` (the Mac app's updates), `crash_reports` (official builds' crash
//! reports). Not allowed: rendering screens, harness imports.
pub mod agent;
pub mod api_admin;
pub mod api_ai;
pub mod api_billing;
pub mod api_chats;
pub mod api_client;
pub mod api_connected_apps;
pub mod api_connectors;
pub mod api_github;
pub mod api_github_app;
pub mod api_imports;
pub mod api_slack;
pub mod api_webhooks;
pub mod app_grant;
pub mod attach;
pub mod bundle;
pub mod crash_reports;
pub mod deep_link;
pub mod global_hotkey;
pub mod launch_config;
pub mod link_previews;
pub mod list_prefs;
pub mod new_issue_link;
pub mod notify;
pub mod open_requests;
pub mod paths;
pub mod server_url;
pub mod session_store;
#[cfg(not(target_family = "wasm"))]
pub mod tls;
pub mod updater;
pub mod window_state;
