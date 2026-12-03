//! The accounts of the open connector: connect another, and one row per connection with its
//! standing, what it reads, sync now (when it syncs), connect again and disconnect.
//!
//! Owns: `render_connector_accounts`.
//! Entry points: called by `render_connector_body`.
//! Depends on: `github::app` (the words a connection is shown with), `widgets`.
use super::super::github::app::{ago, standing, summary_in};
use super::super::*;
use super::probed;
use crate::services::api_connectors::ConnectorStatus;
use crate::services::api_github_app::Connection;
use gpui::Div;

impl Tracklet {
    pub(super) fn render_connector_accounts(
        &mut self,
        s: &ConnectorStatus,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        let label = if s.connections.is_empty() {
            "Connect an account"
        } else {
            "Connect another account"
        };
        let connect =
            s.configured.then(|| {
                let info = s.info.clone();
                button("connector-connect", label, BtnKind::Primary, false, cx)
                    .tooltip_with_shortcut("Opens the web app in your browser", None)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.connect_connector(&info, cx)
                    }))
            });
        let rows: Vec<AnyElement> = s
            .connections
            .iter()
            .enumerate()
            .map(|(i, c)| self.render_connector_account(i, s, c, cx))
            .collect();
        let list = if rows.is_empty() {
            let none = setting_row(
                "No account is connected",
                Some(&format!(
                    "Connecting gives Tracklet access to {}.",
                    s.info.name
                )),
                div().into_any_element(),
                cx,
            );
            card(vec![none.into_any_element()], cx)
        } else {
            card(rows, cx)
        };
        div()
            .child(section_head("Accounts", None, cx))
            .children(s.delayed_since.map(|since| {
                div()
                    .mb(px(12.))
                    .text_size(t.text.small)
                    .text_color(t.colors.danger)
                    .child(format!("Connections are delayed since {}.", ago(since)))
            }))
            .children(connect.map(|b| {
                div()
                    .mb(px(12.))
                    .flex()
                    .child(probed(b, "connector-connect"))
            }))
            .child(list)
    }

    fn render_connector_account(
        &self,
        i: usize,
        s: &ConnectorStatus,
        c: &Connection,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = c.id;
        let (one, many) = s.info.words();
        let (mut health, trouble) = standing(c);
        // Deliveries are only spoken of for a connector that has a webhook.
        if !s.info.can("webhook") && !trouble {
            health = "Connected";
        }
        let listed = self.settings.connections.listed.contains(&id);
        let small = |text: String, tone: gpui::Hsla| {
            div()
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(tone)
                .child(text)
        };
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
            .child(small(
                health.into(),
                if trouble {
                    t.colors.danger
                } else {
                    t.colors.text_meta
                },
            ));
        let action = if c.revoked {
            s.configured.then(|| {
                let info = s.info.clone();
                button(
                    SharedString::from(format!("connection-again-{i}")),
                    "Connect again",
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.connect_connector(&info, cx)
                    }),
                )
            })
        } else {
            s.info.can("sync").then(|| {
                let busy = self.settings.connections.pending.contains(&id);
                button(
                    SharedString::from(format!("connection-sync-{i}")),
                    "Sync now",
                    BtnKind::Secondary,
                    busy,
                    cx,
                )
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.sync_connection(id, cx)),
                )
            })
        };
        let (account, provider, name) = (c.account.clone(), s.info.id.clone(), s.info.name.clone());
        let disconnect = button(
            SharedString::from(format!("connection-remove-{i}")),
            "Disconnect\u{2026}",
            BtnKind::Ghost,
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            let confirm = Confirm::DisconnectConnection {
                provider: provider.clone(),
                name: name.clone(),
                id,
                account: account.clone(),
            };
            this.open_remote_confirm(confirm, cx)
        }));
        let toggle = (!c.repositories.is_empty()).then(|| {
            let label = if listed {
                format!("Hide {many}")
            } else {
                format!("Show {many}")
            };
            let toggle = button(
                SharedString::from(format!("connection-resources-{i}")),
                label,
                BtnKind::Ghost,
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.settings.connections.listed.remove(&id) {
                    this.settings.connections.listed.insert(id);
                }
                cx.notify();
            }));
            div()
                .ml(px(-12.))
                .flex()
                .child(probed(toggle, format!("connection-resources-{i}")))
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
                    .child(small(
                        summary_in(c, display_now_ms(), (&one, &many)),
                        t.colors.text_meta,
                    ))
                    .children(c.problem.clone().map(|p| small(p, t.colors.danger))),
            )
            .children(action)
            .child(disconnect);
        let resources = listed.then(|| {
            div()
                .pt(px(4.))
                .border_t_1()
                .border_color(t.colors.border_subtle)
                .flex()
                .flex_col()
                .children(c.repositories.iter().map(|r| {
                    div()
                        .h(px(24.))
                        .px(px(4.))
                        .flex()
                        .items_center()
                        .font_family(ui::FONT_MONO)
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(s.shown(r))
                }))
        });
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(head)
            .children(toggle)
            .children(resources)
            .into_any_element()
    }
}
