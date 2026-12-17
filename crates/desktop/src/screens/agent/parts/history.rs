//! The person's chats, under when they were used: a column beside the conversation, or a menu in
//! the location bar where there is no room for one. Also the bar's "New chat" and "Changes and
//! rules".
//!
//! Owns: `render_agent_history`, `render_agent_actions`. Probes: `agent-new`, `agent-chat-<n>`,
//! `agent-chats`, `agent-new-chat`, `agent-changes`.
//! Depends on: `words::age_group`.
use super::super::words::age_group;
use super::super::*;
use crate::i18n;
use crate::services::api_chats::ChatSummary;
use gpui::SharedString;

/// Width of the column.
const COLUMN: f32 = 232.;
/// Width of the menu.
const MENU_W: f32 = 320.;
/// Bounds key of the button the menu hangs from.
const TRIGGER: &str = "agent-chats";

/// What the dot of a chat means, if it has one.
fn doing(chat: &ChatSummary) -> Option<&'static str> {
    match chat.status.as_str() {
        "waiting" => Some(i18n::t(i18n::MAC_AGENT_WAITING_FOR_YOU)),
        "queued" | "running" => Some(i18n::t(i18n::MAC_AGENT_ANSWERING)),
        _ => None,
    }
}

impl Tracklet {
    pub(in crate::screens::agent) fn render_agent_history(
        &mut self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let shown = self.agent.shown;
        let new = self
            .agent_history_row(
                "agent-new".into(),
                i18n::t(i18n::MAC_AGENT_NEW_CHAT),
                shown.is_none(),
                cx,
            )
            .child(icon("square-pen", 15., t.colors.text_secondary))
            .child(div().flex_1().child(i18n::t(i18n::MAC_AGENT_NEW_CHAT)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.set_view(View::Agent(None), window, cx)
            }));
        let mut rows = vec![new.into_any_element()];
        let chats = self.agent.chats.items.first().map(|l| l.chats.clone());
        let mut group = "";
        let now = display_now_ms();
        for (i, chat) in chats.unwrap_or_default().into_iter().enumerate() {
            let of = age_group(chat.used_at, now);
            if of != group {
                group = of;
                rows.push(
                    div()
                        .flex_none()
                        .px(px(10.))
                        .pt(px(14.))
                        .pb(px(4.))
                        .text_size(t.text.small)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text_tertiary)
                        .child(of)
                        .into_any_element(),
                );
            }
            let title = self
                .agent_chat_title(Some(chat.id))
                .unwrap_or_else(|| chat.title.clone());
            let state = doing(&chat);
            let name = match state {
                Some(state) => format!("{title}, {}", state.to_lowercase()),
                None => title.clone(),
            };
            let dot = state.map(|_| {
                let color = if chat.status == "waiting" {
                    t.colors.warn
                } else {
                    t.colors.accent
                };
                div().flex_none().size(px(7.)).rounded_full().bg(color)
            });
            let id = chat.id;
            let row = self
                .agent_history_row(
                    format!("agent-chat-{i}").into(),
                    &name,
                    shown == Some(id),
                    cx,
                )
                .child(ui::truncate_with_tooltip(
                    ("agent-chat-title", i),
                    title,
                    t.text.body,
                ))
                .child(div().flex_1())
                .children(dot)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_view(View::Agent(Some(id)), window, cx)
                }));
            rows.push(row.into_any_element());
        }
        let trouble = self.agent.chats.error.clone().map(|e| {
            div()
                .flex_none()
                .px(px(10.))
                .pt(px(10.))
                .text_size(t.text.small)
                .text_color(t.colors.danger)
                .child(i18n::fill(
                    i18n::t(i18n::MAC_AGENT_CHATS_FAILED),
                    "error",
                    e,
                ))
        });
        div()
            .id("agent-history")
            .flex_none()
            .w(px(COLUMN))
            .h_full()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .border_r_1()
            .border_color(t.colors.border_subtle)
            .overflow_y_scroll()
            .children(rows)
            .children(trouble)
            .with_scrollbar()
            .into_any_element()
    }

    /// The frame of a row of the column; the caller fills it.
    fn agent_history_row(
        &self,
        id: SharedString,
        name: &str,
        chosen: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        let probe = ui::probes_enabled().then(|| ui::probe(id.to_string()));
        div()
            .id(id)
            .pressable_selected(name.to_string(), chosen)
            .h(px(30.))
            .flex_none()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(t.radii.md)
            .cursor_pointer()
            .text_size(t.text.body)
            .text_color(if chosen {
                t.colors.text
            } else {
                t.colors.text_secondary
            })
            .when(chosen, |d| d.bg(t.colors.sidebar_active))
            .when(!chosen, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
            .tab_stop_ring(cx)
            .children(probe)
    }

    /// The agent screen's controls in the location bar.
    pub(crate) fn render_agent_actions(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![];
        let chats = self.agent.chats.items.first();
        if !self.agent_chats_beside() && chats.is_some_and(|l| !l.chats.is_empty()) {
            let button = ui::bare_button(TRIGGER, "message-circle", self.agent.menu, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_AGENT_CHATS), None)
                .child(ui::trigger_bounds(TRIGGER))
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(TRIGGER.to_string()))
                })
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.agent.menu = !this.agent.menu;
                    cx.notify();
                }));
            out.push(button.into_any_element());
            out.extend(shared::popover::leaving(
                self,
                cx,
                "agent-menu",
                |t| t.agent.menu,
                |t, v| t.agent.menu = v,
                |t, cx| t.render_agent_menu(cx),
            ));
        }
        if self.agent.shown.is_some() {
            let new = self
                .agent_bar_button(
                    "agent-new-chat",
                    i18n::t(i18n::MAC_AGENT_NEW_CHAT),
                    "square-pen",
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.set_view(View::Agent(None), window, cx)
                }));
            out.push(new.into_any_element());
        }
        let changes = self
            .agent_bar_button(
                "agent-changes",
                i18n::t(i18n::MAC_AGENT_CHANGES_AND_RULES),
                "history",
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_settings_page(SettingsPage::AgentActions, window, cx)
            }));
        out.push(changes.into_any_element());
        out
    }

    /// A button of the bar: its words where there is room for them, else its icon alone.
    fn agent_bar_button(
        &self,
        id: &'static str,
        label: &'static str,
        glyph: &'static str,
        cx: &mut Context<Self>,
    ) -> ui::Button {
        let button = if self.agent_chats_beside() {
            ui::bare_text_button(id, label, Some(glyph), cx)
        } else {
            ui::bare_button(id, glyph, false, cx).tooltip_with_shortcut(label, None)
        };
        button.when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
    }

    fn render_agent_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.agent.menu {
            return None;
        }
        let anchor = shared::popover::trigger(cx, TRIGGER)?;
        let shown = self.agent.shown;
        let chats = self.agent.chats.items.first()?.chats.clone();
        let items: Vec<ui::NavItem> = chats
            .into_iter()
            .enumerate()
            .map(|(i, chat)| {
                let id = chat.id;
                let title = self
                    .agent_chat_title(Some(id))
                    .unwrap_or_else(|| chat.title.clone());
                let probe = ui::probes_enabled().then(|| ui::probe(format!("agent-menu-{i}")));
                let row = ui::menu_row(("agent-menu", i), false, cx)
                    .child(div().flex_1().min_w_0().truncate().child(title.clone()))
                    .children(probe);
                let run = shared::popover::dismiss_with(cx, move |this, window, cx| {
                    this.agent.menu = false;
                    this.set_view(View::Agent(Some(id)), window, cx);
                });
                ui::NavItem::new(row, run)
                    .choice(shown == Some(id))
                    .label(title)
            })
            .collect();
        Some(
            ui::nav_menu(
                "agent-chat-menu",
                i18n::t(i18n::MAC_AGENT_CHATS),
                anchor,
                popover_shell(MENU_W, cx),
            )
            .items(items)
            .max_height(px(360.))
            .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                this.agent.menu = false;
                cx.notify();
            }))
            .into_any_element(),
        )
    }
}
