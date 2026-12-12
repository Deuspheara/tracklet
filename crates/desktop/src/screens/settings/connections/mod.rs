//! The connections pages (ADR 0030): every connector the server knows, and one connector's
//! screen drawn from its description (connect, accounts, sync now, disconnect, each team's choice
//! of resources). A connector with a page of its own (GitHub) links to it for what only it has.
//!
//! Owns: `Tracklet::render_connections_page`. Parts: `account` (one connection), `teams` (each
//! team's resources), `actions`, `state`, `capture`.
//! Entry points: `render_connections_page` (from `settings/mod.rs`).
//! Depends on: `widgets`, `services::api_connectors`.
use super::*;
use crate::i18n;
use crate::services::api_connectors::{ConnectorInfo, ConnectorStatus, ConnectorSummary};

mod account;
mod actions;
mod capture;
mod state;
mod teams;

pub use state::ConnectionsSettings;

/// Record where a control is, so that captures and tests can aim at it.
fn probed<E: ParentElement + FluentBuilder>(el: E, key: impl Into<String>) -> E {
    let key = key.into();
    el.when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
}

/// What a connector's line says of the workspace's connections.
pub(crate) fn standing_line(c: &ConnectorSummary) -> String {
    if c.revoked > 0 {
        i18n::fill(
            i18n::t(i18n::MAC_INTEGRATIONS_LOST_ACCESS),
            "count",
            c.revoked,
        )
    } else if c.connections == 1 {
        i18n::t(i18n::MAC_INTEGRATIONS_CONNECTED).into()
    } else if c.connections > 1 {
        i18n::fill(
            i18n::t(i18n::MAC_INTEGRATIONS_COUNT_CONNECTED),
            "count",
            c.connections,
        )
    } else if c.configured {
        i18n::t(i18n::MAC_INTEGRATIONS_NOT_CONNECTED).into()
    } else {
        i18n::t(i18n::MAC_INTEGRATIONS_NOT_SET_UP_ON_THIS_SERVER).into()
    }
}

/// Our words for what a connector does, by its id. The server only says it in English.
fn summary_message(id: &str) -> Option<i18n::Msg> {
    Some(match id {
        "github" => i18n::INTEGRATIONS_SUMMARY_GITHUB,
        "gitlab" => i18n::INTEGRATIONS_SUMMARY_GITLAB,
        "sentry" => i18n::INTEGRATIONS_SUMMARY_SENTRY,
        "slack" => i18n::INTEGRATIONS_SUMMARY_SLACK,
        "teams" => i18n::INTEGRATIONS_SUMMARY_TEAMS,
        _ => return None,
    })
}

/// A connector's line about itself. English readers get the server's text as sent; others get
/// our translation, when we have one.
fn summary_of(info: &ConnectorInfo) -> &str {
    match summary_message(&info.id) {
        Some(ours) if i18n::code() != "en" => i18n::t(ours),
        _ => &info.summary,
    }
}

impl Tracklet {
    pub(crate) fn render_connections_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.settings_my_role() < ROLE_ADMIN {
            let body = div().mt(px(24.)).child(card(
                vec![
                    setting_row(
                        i18n::t(i18n::MAC_INTEGRATIONS_MANAGED_BY_ADMINS),
                        Some(i18n::t(i18n::MAC_INTEGRATIONS_ASK_AN_OWNER_OR_ADMIN_OF)),
                        div().into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            ));
            return self.render_settings_frame(
                i18n::t(i18n::MAC_INTEGRATIONS_CONNECTIONS),
                true,
                body.into_any_element(),
                cx,
            );
        }
        match self.settings.connections.open.clone() {
            Some(_) => self.render_connector_screen(cx),
            None => self.render_connector_list(cx),
        }
    }

    fn render_connector_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let list = self.settings.connections.list.clone();
        let intro = div()
            .mt(px(8.))
            .mb(px(24.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_meta)
            .child(i18n::t(
                i18n::MAC_INTEGRATIONS_PRODUCTS_THIS_WORKSPACE_READS_FROM_AND,
            ));
        let rows: Vec<AnyElement> = list
            .items
            .iter()
            .map(|c| {
                let id = c.info.id.clone();
                let key = format!("connector-{id}");
                let open = button(
                    SharedString::from(key.clone()),
                    i18n::t(i18n::MAC_INTEGRATIONS_OPEN),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_connector(id.clone(), cx)
                }));
                let trouble = c.revoked > 0;
                let control = div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(if trouble {
                                t.colors.danger
                            } else {
                                t.colors.text_meta
                            })
                            .child(standing_line(c)),
                    )
                    .child(probed(open, key));
                setting_row(
                    &c.info.name,
                    Some(summary_of(&c.info)),
                    control.into_any_element(),
                    cx,
                )
                .into_any_element()
            })
            .collect();
        let body = div()
            .child(intro)
            .children(self.render_remote_status(
                &list,
                i18n::t(i18n::MAC_INTEGRATIONS_THE_CONNECTIONS),
                SettingsPage::Connections,
                cx,
            ))
            .children((!rows.is_empty()).then(|| card(rows, cx)));
        self.render_settings_frame(
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECTIONS),
            true,
            body.into_any_element(),
            cx,
        )
    }

    fn render_connector_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let status = self.settings.connections.current().cloned();
        let name = status
            .as_ref()
            .map(|s| s.info.name.clone())
            .or_else(|| {
                self.settings
                    .connections
                    .opened()
                    .map(|c| c.info.name.clone())
            })
            .unwrap_or_else(|| i18n::t(i18n::MAC_INTEGRATIONS_CONNECTION).into());
        let back = button(
            "connections-back",
            i18n::t(i18n::MAC_INTEGRATIONS_ALL_CONNECTIONS),
            BtnKind::Ghost,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_connector(cx)));
        let mut body = div().child(
            div()
                .mt(px(4.))
                .ml(px(-12.))
                .flex()
                .child(probed(back, "connections-back")),
        );
        let remote = self.settings.connections.status.clone();
        body = body.children(self.render_remote_status(
            &remote,
            i18n::t(i18n::MAC_INTEGRATIONS_THIS_CONNECTION),
            SettingsPage::Connections,
            cx,
        ));
        if let Some(status) = status {
            body = body
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(t.text.body)
                        .line_height(px(20.))
                        .text_color(t.colors.text_meta)
                        .child(summary_of(&status.info).to_string()),
                )
                .child(self.render_connector_body(&status, cx));
        }
        self.render_settings_frame(name, true, body.into_any_element(), cx)
    }

    fn render_connector_body(&mut self, s: &ConnectorStatus, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let note = |text: String, tone: gpui::Hsla| {
            div()
                .mt(px(12.))
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(tone)
                .child(text)
        };
        let mut body = div();
        if !s.configured {
            let needs = if s.info.settings.is_empty() {
                String::new()
            } else {
                format!(
                    " {}",
                    i18n::fill(
                        i18n::t(i18n::MAC_INTEGRATIONS_IT_NEEDS),
                        "settings",
                        s.info.settings.join(", "),
                    )
                )
            };
            body = body.child(note(
                i18n::fill(
                    &i18n::fill(
                        i18n::t(i18n::MAC_INTEGRATIONS_NOT_SET_UP_FOR),
                        "name",
                        &s.info.name,
                    ),
                    "needs",
                    &needs,
                ),
                t.colors.text_meta,
            ));
        }
        if s.info.page.as_deref() == Some("github") {
            let more = button(
                "connector-own-page",
                i18n::fill(
                    i18n::t(i18n::MAC_INTEGRATIONS_MORE_SETTINGS),
                    "name",
                    &s.info.name,
                ),
                BtnKind::Secondary,
                false,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_settings_page(SettingsPage::Github, window, cx)
            }));
            body = body.child(
                div()
                    .mt(px(12.))
                    .flex()
                    .child(probed(more, "connector-own-page")),
            );
        }
        if !s.background && s.info.can("sync") && !s.connections.is_empty() {
            body = body.child(note(
                i18n::t(i18n::MAC_INTEGRATIONS_THIS_SERVER_RUNS_NO_BACKGROUND_WORK).into(),
                t.colors.danger,
            ));
        }
        body = body.child(self.render_connector_accounts(s, cx));
        if s.info.per_team && !s.choices.is_empty() {
            body = body.child(self.render_connector_teams(s, cx));
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connector_line_says_the_worst_thing_first() {
        let mut c = ConnectorSummary::default();
        assert_eq!(standing_line(&c), "Not set up on this server");
        c.configured = true;
        assert_eq!(standing_line(&c), "Not connected");
        c.connections = 2;
        assert_eq!(standing_line(&c), "2 connected");
        c.revoked = 1;
        assert_eq!(standing_line(&c), "1 lost access");
    }

    #[test]
    fn known_connectors_have_our_words_and_others_keep_the_servers() {
        for id in ["github", "gitlab", "sentry", "slack", "teams"] {
            let ours = summary_message(id).expect(id);
            assert_ne!(ours.0[1], ours.english(), "{id} is not translated");
        }
        assert!(summary_message("standin").is_none());
    }
}
