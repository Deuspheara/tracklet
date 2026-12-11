//! The GitHub settings page: the GitHub App's connections, which teams may be linked and moved,
//! and the repository webhook: connect, the steps to follow in GitHub, the latest delivery and
//! disconnecting.
//!
//! Owns: `Tracklet::render_github_page`. Parts: `app` (the GitHub App), `setup` (the webhook's
//! steps and delivery status), `teams` (per team rules), `dialog` (the secret shown once),
//! `actions`, `state`, `capture`.
//! Entry points: `render_github_page` (from `settings/mod.rs`).
//! Depends on: `widgets`, `services::api_github`.
use super::*;
use crate::i18n;

mod actions;
pub(crate) mod app;
mod capture;
mod dialog;
mod setup;
mod state;
mod teams;

pub use state::GithubSettings;

/// Record where a control is, so that captures and tests can aim at it.
fn probed<E: ParentElement + FluentBuilder>(el: E, key: impl Into<String>) -> E {
    let key = key.into();
    el.when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
}

impl Tracklet {
    pub(crate) fn render_github_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let intro = div()
            .mt(px(8.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_meta)
            .child(i18n::t(i18n::MAC_INTEGRATIONS_GITHUB_INTRO));
        let mut body = div().child(intro);
        if !admin {
            body = body.child(div().mt(px(24.)).child(card(
                vec![
                    setting_row(
                        i18n::t(i18n::MAC_INTEGRATIONS_MANAGED_BY_ADMINS),
                        Some(i18n::t(i18n::MAC_INTEGRATIONS_ASK_AN_OWNER_OR_ADMIN_OF2)),
                        div().into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            )));
        } else {
            body = body.child(self.render_github_ways(cx));
        }
        self.render_settings_frame(
            i18n::t(i18n::MAC_INTEGRATIONS_GITHUB),
            true,
            body.into_any_element(),
            cx,
        )
    }

    /// Both ways GitHub can reach the workspace, and the team rules they share.
    fn render_github_ways(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let status = self.settings.github.current().cloned();
        let app = self.settings.github.current_app().cloned();
        let teams = self.settings.github.teams().to_vec();
        let mut body = div();
        let list = self.settings.github.status.clone();
        body = body.children(self.render_remote_status(
            &list,
            i18n::t(i18n::MAC_INTEGRATIONS_THE_GITHUB_CONNECTION),
            SettingsPage::Github,
            cx,
        ));
        let app_list = self.settings.github.app.clone();
        if app_list.error.is_some() {
            body = body.children(self.render_remote_status(
                &app_list,
                i18n::t(i18n::MAC_INTEGRATIONS_THE_GITHUB_APP),
                SettingsPage::Github,
                cx,
            ));
        }
        if let Some(app) = &app {
            body = body.child(self.render_github_app(app, cx));
        }
        let webhook = status.as_ref().filter(|s| s.connected);
        if let Some(s) = webhook {
            body = body.child(self.render_github_setup(s, cx));
        }
        if !teams.is_empty() {
            body = body.child(self.render_github_teams(&teams, cx));
        }
        match status {
            Some(s) if s.connected => body
                .child(self.render_github_naming(cx))
                .child(self.render_github_danger(cx)),
            // Beside a working app the webhook is the other way, said briefly.
            Some(s) if app.is_some() => body
                .child(section_head(
                    i18n::t(i18n::MAC_INTEGRATIONS_REPOSITORY_WEBHOOK),
                    Some(if s.configured {
                        i18n::t(i18n::MAC_INTEGRATIONS_ONE_REPOSITORY_TELLS_TRACKLET_OF_ITS)
                    } else {
                        i18n::t(i18n::MAC_INTEGRATIONS_THE_SERVER_HAS_NO_SECRET_KEY)
                    }),
                    cx,
                ))
                .children(
                    s.configured
                        .then(|| self.render_github_connect(cx).mt(px(0.))),
                ),
            Some(s) if !s.configured => body.child(self.render_github_unconfigured(cx)),
            Some(_) => body.child(self.render_github_connect(cx)),
            None => body,
        }
    }
}
