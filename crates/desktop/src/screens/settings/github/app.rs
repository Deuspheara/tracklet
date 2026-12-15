//! The GitHub App on the GitHub page: connect an account, how each connection is doing, the
//! repositories it reads, sync now and disconnect.
//!
//! Owns: `render_github_app`, and the words any connection is shown with (`standing`,
//! `summary_in`), which the connections pages share.
//! Entry points: called by `render_github_page`.
//! Depends on: `services::api_github_app`, `widgets`.
use super::super::*;
use super::probed;
use crate::i18n;
use crate::services::api_github_app::{Connection, GithubApp, Health};
use gpui::Div;

/// What a connection is doing, the worst thing first, and whether that is trouble.
pub(crate) fn standing(c: &Connection) -> (&'static str, bool) {
    if c.revoked {
        (i18n::t(i18n::MAC_INTEGRATIONS_ACCESS_REMOVED), true)
    } else if c.problem.is_some() {
        (i18n::t(i18n::MAC_INTEGRATIONS_SYNC_FAILING), true)
    } else {
        match c.health {
            Health::Failing => (i18n::t(i18n::MAC_INTEGRATIONS_DELIVERIES_MISSED), true),
            Health::Healthy => (i18n::t(i18n::MAC_INTEGRATIONS_RECEIVING_DELIVERIES), false),
            Health::Unproven => (i18n::t(i18n::MAC_INTEGRATIONS_NO_DELIVERIES_LATELY), false),
        }
    }
}

pub(crate) fn ago(at_ms: i64) -> String {
    match crate::data::ago(at_ms) {
        a if a == i18n::t(i18n::MAC_DATA_NOW) => i18n::t(i18n::MAC_INTEGRATIONS_JUST_NOW).into(),
        a => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_AGO), "time", a),
    }
}

/// The line under a connection: what it reads and when.
fn summary(c: &Connection, now_ms: i64) -> String {
    summary_in(
        c,
        now_ms,
        (
            i18n::t(i18n::MAC_INTEGRATIONS_REPOSITORY),
            i18n::t(i18n::MAC_INTEGRATIONS_REPOSITORIES),
        ),
    )
}

/// The same, in a connector's words for what it reads: (one, several).
pub(crate) fn summary_in(c: &Connection, now_ms: i64, words: (&str, &str)) -> String {
    if c.revoked {
        return i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_AGAIN_TO_GIVE_TRACKLET_ACCESS).into();
    }
    let Some(synced) = c.synced_at else {
        return i18n::t(i18n::MAC_INTEGRATIONS_NOT_READ_YET).into();
    };
    let count = c.repositories.len();
    let unit = if count == 1 { words.0 } else { words.1 };
    let mut parts = vec![
        format!("{count} {unit}"),
        i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_READ_AT), "time", ago(synced)),
    ];
    if let Some(changed) = c.changed_at {
        parts.push(i18n::fill(
            i18n::t(i18n::MAC_INTEGRATIONS_LAST_CHANGE),
            "time",
            ago(changed),
        ));
    }
    if let Some(next) = c.next_sync_at {
        parts.push(i18n::fill(
            i18n::t(i18n::MAC_INTEGRATIONS_NEXT_READ),
            "time",
            crate::screens::shared::agent_words::until(next, now_ms),
        ));
    }
    parts.join(" \u{b7} ")
}

impl Tracklet {
    pub(super) fn render_github_app(&mut self, app: &GithubApp, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let warn = |text: String| {
            div()
                .mb(px(12.))
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(t.colors.danger)
                .child(text)
        };
        let label = if app.connections.is_empty() {
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_AN_ACCOUNT)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_ANOTHER_ACCOUNT)
        };
        let connect = app.configured.then(|| {
            button("gh-app-connect", label, BtnKind::Primary, false, cx)
                .tooltip_with_shortcut(
                    i18n::t(i18n::MAC_INTEGRATIONS_OPENS_THE_WEB_APP_IN_YOUR),
                    None,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.connect_github_app(cx)))
        });
        let rows: Vec<AnyElement> = app
            .connections
            .iter()
            .enumerate()
            .map(|(i, c)| self.render_github_connection(i, c, app.configured, cx))
            .collect();
        let list = if rows.is_empty() {
            let none = setting_row(
                i18n::t(i18n::MAC_INTEGRATIONS_NO_ACCOUNT_IS_CONNECTED),
                Some(i18n::t(
                    i18n::MAC_INTEGRATIONS_CONNECTING_INSTALLS_THE_APP_ON_A,
                )),
                div().into_any_element(),
                cx,
            );
            card(vec![none.into_any_element()], cx)
        } else {
            card(rows, cx)
        };
        div()
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_GITHUB_APP),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_PULLS_READ)),
                cx,
            ))
            .children((!app.background).then(|| {
                warn(i18n::t(i18n::MAC_INTEGRATIONS_THIS_SERVER_RUNS_NO_BACKGROUND_WORK).into())
            }))
            .children(app.delayed_since.map(|since| {
                warn(i18n::fill(
                    i18n::t(i18n::MAC_INTEGRATIONS_INTEGRATIONS_DELAYED),
                    "since",
                    ago(since),
                ))
            }))
            .children(connect.map(|b| div().mb(px(12.)).flex().child(b)))
            .child(list)
    }

    fn render_github_connection(
        &self,
        i: usize,
        c: &Connection,
        configured: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = c.id;
        let (health, trouble) = standing(c);
        let listed = self.settings.github.listed.contains(&id);
        let title = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(c.account.clone()),
            )
            .child(
                div()
                    .text_size(t.text.small)
                    .text_color(if trouble {
                        t.colors.danger
                    } else {
                        t.colors.text_meta
                    })
                    .child(health),
            );
        let small = |text: String, tone: gpui::Hsla| {
            div()
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(tone)
                .child(text)
        };
        let action = if c.revoked {
            configured.then(|| {
                button(
                    SharedString::from(format!("gh-app-again-{i}")),
                    i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_AGAIN),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.connect_github_app(cx)))
            })
        } else {
            let busy = self.settings.github.pending.contains(&id);
            Some(
                button(
                    SharedString::from(format!("gh-app-sync-{i}")),
                    i18n::t(i18n::MAC_INTEGRATIONS_SYNC_NOW),
                    BtnKind::Secondary,
                    busy,
                    cx,
                )
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.sync_github_app(id, cx)),
                ),
            )
        };
        let account = c.account.clone();
        let disconnect = button(
            SharedString::from(format!("gh-app-remove-{i}")),
            i18n::t(i18n::MAC_INTEGRATIONS_DISCONNECT2),
            BtnKind::Ghost,
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            let account = account.clone();
            this.open_remote_confirm(Confirm::DisconnectGithubApp { id, account }, cx)
        }));
        let toggle = (!c.repositories.is_empty()).then(|| {
            let label = if listed {
                i18n::t(i18n::MAC_INTEGRATIONS_HIDE_REPOSITORIES)
            } else {
                i18n::t(i18n::MAC_INTEGRATIONS_SHOW_REPOSITORIES)
            };
            let toggle = button(
                SharedString::from(format!("gh-app-repos-{i}")),
                label,
                BtnKind::Ghost,
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.settings.github.listed.remove(&id) {
                    this.settings.github.listed.insert(id);
                }
                cx.notify();
            }));
            div().ml(px(-12.)).flex().child(toggle)
        });
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(title)
                    .child(small(summary(c, display_now_ms()), t.colors.text_meta))
                    .children(c.problem.clone().map(|p| small(p, t.colors.danger))),
            )
            .children(action)
            .child(disconnect);
        let repositories = listed.then(|| {
            let rows = c.repositories.iter().enumerate().map(|(n, repo)| {
                let address = format!("https://github.com/{repo}");
                let key = format!("gh-app-repo-{i}-{n}");
                probed(
                    div()
                        .id(SharedString::from(key.clone()))
                        .pressable(repo.clone())
                        .h(px(24.))
                        .px(px(4.))
                        .flex()
                        .items_center()
                        .rounded(t.radii.md)
                        .cursor_pointer()
                        .hover_bg(t.colors.row_hover, t.radii.md)
                        .focusable()
                        .focus_visible(|s| s.bg(t.colors.row_hover))
                        .font_family(ui::FONT_MONO)
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.open_git_link(&address, cx)
                        }))
                        .child(repo.clone()),
                    key,
                )
            });
            div()
                .pt(px(4.))
                .border_t_1()
                .border_color(t.colors.border_subtle)
                .flex()
                .flex_col()
                .children(rows)
        });
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(head)
            .children(toggle)
            .children(repositories)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn a_connection_says_the_worst_thing_first() {
        let mut c = Connection {
            id: Uuid::nil(),
            account: "acme".into(),
            revoked: false,
            health: Health::Healthy,
            synced_at: None,
            next_sync_at: None,
            changed_at: None,
            problem: None,
            repositories: vec!["acme/app".into()],
        };
        assert_eq!(standing(&c), ("Receiving deliveries", false));
        assert_eq!(summary(&c, 0), "Not read yet.");
        c.health = Health::Failing;
        assert_eq!(standing(&c), ("Deliveries missed", true));
        c.problem = Some("x".into());
        assert_eq!(standing(&c).0, "Sync failing");
        c.revoked = true;
        assert_eq!(standing(&c).0, "Access removed");
        assert!(summary(&c, 0).starts_with("Connect again"));
    }
}
