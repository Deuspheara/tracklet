//! Settings area: its own left nav, pages (preferences, profile, notifications, labels, workspace, teams, members, API tokens, connecting agents, agent actions, connections, GitHub, webhooks, Jira import) and the dialogs they share.
//!
//! Owns: Dispatch of the settings pages and the page frame; per-page code lives in the sibling files.
//! Entry points: `settings_page`, `settings_frame`, `settings_nav`, `settings_overlay` (all `Tracklet` methods).
//! Depends on: `state`, `prefs`, per-page modules. Writes to synced entities go through `Tracklet::mutate` (optimistic); local-only data lives in a JSON file.
use super::*;
use crate::api_client::ApiClient;
use gpui::{App, Div, Entity as GEntity, SharedString, Subscription, actions};
use protocol::Op;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ui::{TextInput, TextInputEvent};
use web_time::Instant;

mod actions;
mod agent_actions;
mod agent_rename;
mod agents;
mod avatar;
mod capture;
mod connect;
mod connected_apps;
mod connections;
mod dialogs;
mod email;
mod github;
mod jira;
mod labels;
mod members;
mod nav;
mod notifications;
mod preferences;
mod prefs;
mod profile;
mod remote;
mod slack;
mod state;
mod subscription;
mod teams;
mod templates;
mod tokens;
mod webhooks;
mod widgets;
mod workspace;

pub use crate::screens::shared::remote::Remote;
pub use agent_actions::AgentActions;
pub use connect::ConnectSettings;
pub use connections::ConnectionsSettings;
pub use github::GithubSettings;
pub use jira::JiraSettings;
pub(crate) use preferences::{beta_updates_wanted, crash_reports_wanted, global_shortcut_wanted};
pub use prefs::*;
pub use state::*;
#[cfg(test)]
pub(crate) use teams::Automation;
pub use webhooks::WebhookSettings;
pub(crate) use widgets::*;

actions!(settings, [GoSettings, CloseSettingsDialog]);

impl Tracklet {
    /// Scrollable page: 40 px side padding, title at y = 72. `narrow` centres a 640 column (form pages).
    pub(crate) fn render_settings_frame(
        &self,
        title: impl Into<SharedString>,
        narrow: bool,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let back = matches!(self.view, View::Settings(p) if nav::in_connections(p)).then(|| {
            let back = button(
                "settings-to-connections",
                crate::i18n::t(crate::i18n::MAC_INTEGRATIONS_ALL_CONNECTIONS),
                BtnKind::Ghost,
                false,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_settings_page(SettingsPage::Connections, window, cx)
            }));
            div()
                .mt(px(-32.))
                .mb(px(4.))
                .ml(px(-12.))
                .flex()
                .child(back)
        });
        let inner = div()
            .w_full()
            .when(narrow, |d| d.max_w(px(640.)).mx_auto())
            .flex()
            .flex_col()
            .children(back)
            .child(
                div()
                    .h(px(32.))
                    .flex_none()
                    .font_family(ui::FONT_DISPLAY)
                    .text_size(px(24.))
                    .line_height(px(32.))
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(title.into()),
            )
            .child(body);
        div()
            .id("settings-scroll")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .bg(t.colors.canvas)
            .px(px(40.))
            .pt(px(64.))
            .pb(px(48.))
            .child(inner)
            .with_scrollbar()
            .into_any_element()
    }

    /// Settings page.
    pub(crate) fn render_settings_page(
        &mut self,
        page: SettingsPage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match page {
            SettingsPage::Preferences => self.render_preferences_page(cx),
            SettingsPage::Profile => self.render_profile_page(cx),
            SettingsPage::Notifications => self.render_notifications_page(cx),
            SettingsPage::Connect => self.render_connect_page(cx),
            SettingsPage::AgentActions => self.render_agent_actions_page(cx),
            SettingsPage::Labels => self.render_labels_page(cx),
            SettingsPage::Templates => self.render_templates_page(cx),
            SettingsPage::Workspace => self.render_workspace_page(cx),
            SettingsPage::Teams => self.render_teams_page(cx),
            SettingsPage::Members => self.render_members_page(cx),
            SettingsPage::Tokens => self.render_tokens_page(cx),
            SettingsPage::ConnectedApps => self.render_connected_apps_page(cx),
            SettingsPage::Connections => self.render_connections_page(cx),
            SettingsPage::Github => self.render_github_page(cx),
            SettingsPage::Webhooks => self.render_webhooks_page(cx),
            SettingsPage::Subscription => self.render_subscription_page(cx),
        }
    }
}
