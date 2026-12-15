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

/// Where a line's button leads.
enum Opens {
    Page(SettingsPage),
    Connector(String),
}

/// One line of the hub.
struct Line {
    key: String,
    mark: &'static str,
    title: String,
    about: String,
    /// Said instead of "Connected" when a connection lost its access.
    lost: Option<String>,
    connected: bool,
    /// The server was never given what this connector needs.
    unset: bool,
    verb: i18n::Msg,
    opens: Opens,
}

/// A connector in one short line; an unknown one says what the server says of it.
fn short_of(info: &ConnectorInfo) -> &str {
    let ours = match info.id.as_str() {
        "gitlab" => i18n::MAC_INTEGRATIONS_HUB_GITLAB,
        "sentry" => i18n::MAC_INTEGRATIONS_HUB_SENTRY,
        "slack" => i18n::MAC_INTEGRATIONS_HUB_SLACK,
        "teams" => i18n::MAC_INTEGRATIONS_HUB_TEAMS,
        _ => return &info.summary,
    };
    i18n::t(ours)
}

impl Tracklet {
    pub(crate) fn render_connections_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // A screen left open across a change of role or workspace must not outlive the right to it.
        match self.settings.connections.open {
            Some(_) if self.settings_my_role() >= ROLE_ADMIN => self.render_connector_screen(cx),
            _ => self.render_connector_list(cx),
        }
    }

    /// Tools, agents and authorized apps, one line each with one button. What each line opens
    /// keeps every function: the pages of GitHub, webhooks, agents and apps, and each
    /// connector's screen.
    fn render_connector_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let list = self.settings.connections.list.clone();
        let intro = div()
            .mt(px(8.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_meta)
            .child(i18n::t(i18n::MAC_INTEGRATIONS_HUB_INTRO));
        let tools = if admin {
            self.hub_tools(cx)
        } else {
            vec![
                setting_row(
                    i18n::t(i18n::MAC_INTEGRATIONS_MANAGED_BY_ADMINS),
                    Some(i18n::t(i18n::MAC_INTEGRATIONS_ASK_AN_OWNER_OR_ADMIN_OF)),
                    div().into_any_element(),
                    cx,
                )
                .into_any_element(),
            ]
        };
        let agents = vec![self.hub_row(
            Line {
                key: "hub-agents".into(),
                mark: "bot",
                title: i18n::t(i18n::MAC_INTEGRATIONS_HUB_YOUR_AGENTS).into(),
                about: i18n::t(i18n::MAC_INTEGRATIONS_HUB_AGENT_NAMES).into(),
                lost: None,
                connected: false,
                unset: false,
                verb: i18n::MAC_INTEGRATIONS_HUB_CONNECT,
                opens: Opens::Page(SettingsPage::Connect),
            },
            cx,
        )];
        let apps: Vec<(String, String)> = self
            .settings
            .connected_apps
            .items
            .iter()
            .map(|a| (a.name.clone(), a.domain.clone().unwrap_or_default()))
            .collect();
        let apps: Vec<AnyElement> = apps
            .into_iter()
            .enumerate()
            .map(|(i, (name, domain))| {
                let about = if domain.is_empty() {
                    i18n::t(i18n::MAC_INTEGRATIONS_AN_APP_ON_ADEVICE).into()
                } else {
                    domain
                };
                let line = Line {
                    key: format!("hub-app-{i}"),
                    mark: "external-link",
                    title: name,
                    about,
                    lost: None,
                    connected: true,
                    unset: false,
                    verb: i18n::MAC_INTEGRATIONS_HUB_MANAGE,
                    opens: Opens::Page(SettingsPage::ConnectedApps),
                };
                self.hub_row(line, cx)
            })
            .collect();
        let group = |title: i18n::Msg, rows: Vec<AnyElement>, cx: &App| {
            div()
                .child(section_head(i18n::t(title), None, cx))
                .child(card(rows, cx))
        };
        let status = admin.then(|| {
            self.render_remote_status(
                &list,
                i18n::t(i18n::MAC_INTEGRATIONS_THE_CONNECTIONS),
                SettingsPage::Connections,
                cx,
            )
        });
        let body = div()
            .child(intro)
            .children(status.flatten())
            .child(group(i18n::MAC_INTEGRATIONS_HUB_TOOLS, tools, cx))
            .child(group(i18n::MAC_INTEGRATIONS_HUB_AGENTS, agents, cx))
            .children((!apps.is_empty()).then(|| group(i18n::MAC_INTEGRATIONS_HUB_APPS, apps, cx)));
        self.render_settings_frame(
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECTIONS),
            true,
            body.into_any_element(),
            cx,
        )
    }

    /// GitHub, then the server's other connectors, then webhooks. The stand-in connector is a
    /// test aid and is never listed.
    fn hub_tools(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let items = self.settings.connections.list.items.clone();
        let github = items.iter().find(|c| c.info.id == "github");
        let github_linked = github.is_some_and(|c| c.connections > 0)
            || self.settings.github.current().is_some_and(|s| s.connected);
        let verb = |linked: bool, unset: bool| {
            if linked {
                i18n::MAC_INTEGRATIONS_HUB_MANAGE
            } else if unset {
                i18n::MAC_INTEGRATIONS_HUB_VIEW
            } else {
                i18n::MAC_INTEGRATIONS_HUB_CONNECT
            }
        };
        let lost = |c: &ConnectorSummary| (c.revoked > 0).then(|| standing_line(c));
        let unset = github.is_some_and(|c| !c.configured) && !github_linked;
        let mut lines = vec![Line {
            key: "connector-github".into(),
            mark: "github-invertocat",
            title: i18n::t(i18n::MAC_INTEGRATIONS_GITHUB).into(),
            about: i18n::t(i18n::MAC_INTEGRATIONS_HUB_GITHUB).into(),
            lost: github.and_then(lost),
            connected: github_linked,
            unset,
            verb: verb(github_linked, unset),
            // The connector's screen has the accounts and each team's choice, and leads on to
            // GitHub's own page; without it (not listed yet) that page is all there is.
            opens: match github {
                Some(c) => Opens::Connector(c.info.id.clone()),
                None => Opens::Page(SettingsPage::Github),
            },
        }];
        for c in items
            .iter()
            .filter(|c| !matches!(c.info.id.as_str(), "github" | "standin"))
        {
            let linked = c.connections > 0;
            let unset = !c.configured && !linked;
            lines.push(Line {
                key: format!("connector-{}", c.info.id),
                mark: "link",
                title: c.info.name.clone(),
                about: short_of(&c.info).to_string(),
                lost: lost(c),
                connected: linked,
                unset,
                verb: verb(linked, unset),
                opens: Opens::Connector(c.info.id.clone()),
            });
        }
        // Unknown while loading or after a failure: "Add" would claim there is none.
        let count = self.settings.webhooks.current().map(|l| l.hooks.len());
        let hooks = count.is_some_and(|n| n > 0);
        lines.push(Line {
            key: "hub-webhooks".into(),
            mark: "send",
            title: i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOKS).into(),
            about: i18n::t(i18n::MAC_INTEGRATIONS_HUB_WEBHOOKS).into(),
            lost: None,
            connected: hooks,
            unset: false,
            verb: if count != Some(0) {
                i18n::MAC_INTEGRATIONS_HUB_MANAGE
            } else {
                i18n::MAC_INTEGRATIONS_HUB_ADD
            },
            opens: Opens::Page(SettingsPage::Webhooks),
        });
        lines
            .into_iter()
            .map(|line| self.hub_row(line, cx))
            .collect()
    }

    fn hub_row(&mut self, line: Line, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let opens = line.opens;
        // Heard alone, "Manage" does not say what it manages: the name carries the line.
        let mut said = format!("{}, {}", i18n::t(line.verb), line.title);
        let standing = if line.connected {
            Some(i18n::t(i18n::MAC_INTEGRATIONS_CONNECTED))
        } else {
            line.unset
                .then(|| i18n::t(i18n::MAC_INTEGRATIONS_NOT_SET_UP_ON_THIS_SERVER))
        };
        if let Some(state) = line.lost.as_deref().or(standing) {
            said = format!("{said}, {state}");
        }
        let act = button(
            SharedString::from(line.key.clone()),
            i18n::t(line.verb),
            BtnKind::Secondary,
            false,
            cx,
        )
        .accessibility_label(said)
        .on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| match &opens {
                Opens::Page(page) => this.open_settings_page(*page, window, cx),
                Opens::Connector(id) => this.open_connector(id.clone(), cx),
            }),
        );
        let state = match line.lost {
            Some(text) => Some(state_pill(text, Some(t.colors.danger), cx)),
            None => {
                standing.map(|text| state_pill(text, line.connected.then_some(t.colors.ok), cx))
            }
        };
        // On a phone the state takes a line of its own under the words.
        let (below, beside) = if self.nav.phone() {
            (state.map(|s| div().flex().child(s)), None)
        } else {
            (None, state)
        };
        let words = |text: String| {
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(text)
        };
        div()
            .min_h(px(60.))
            .px(px(12.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(tile(line.mark, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        words(line.title)
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text),
                    )
                    .child(
                        words(line.about)
                            .text_size(t.text.small)
                            .text_color(t.colors.text_meta),
                    )
                    .children(below),
            )
            .children(beside)
            .child(probed(act, line.key))
            .into_any_element()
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
