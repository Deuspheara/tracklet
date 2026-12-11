//! Shared rendering of list-style menus: leading glyphs, rows, search row and panel shell.
//!
//! Owns: `render_menu_rows`, `render_menu_search`, `render_menu_panel`.
//! Entry points: used by `layout` and the bulk bar.
//! Depends on: `super::entry`.
use super::*;
use crate::i18n;

impl Tracklet {
    pub(crate) fn render_menu_lead(&self, l: &Lead, cx: &App) -> Option<AnyElement> {
        let t = theme(cx);
        let el = match l {
            Lead::None => return None,
            Lead::Icon(n) => icon(n, 16., t.colors.text_tertiary).into_any_element(),
            Lead::Status(k, c) => status_icon(*k, *c, 14.),
            Lead::Dot(c) => div().size(px(8.)).rounded_full().bg(*c).into_any_element(),
            Lead::Avatar(n, ag) => avatar(n, *ag, 16.).into_any_element(),
            Lead::Prio(p) => priority_icon(*p, cx),
        };
        Some(
            div()
                .w(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(el)
                .into_any_element(),
        )
    }

    pub(crate) fn render_menu_rows(
        &self,
        es: &[Entry],
        sel: usize,
        level: usize,
        active: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = theme(cx);
        let mut out = vec![];
        for (i, e) in es.iter().enumerate() {
            if e.sep {
                out.push(
                    div()
                        .h(px(1.))
                        .flex_none()
                        .mx(px(4.))
                        .my(px(4.))
                        .bg(t.colors.border_subtle)
                        .into_any_element(),
                );
            }
            if e.title {
                out.push(
                    div()
                        .h(px(28.))
                        .flex_none()
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(e.label.clone())
                        .into_any_element(),
                );
                continue;
            }
            let act = e.act.clone();
            let hot = i == sel && (active || level == 0);
            let color = if e.danger {
                t.colors.danger
            } else {
                t.colors.text_secondary
            };
            let mut lead = if e.danger {
                if let Lead::Icon(n) = &e.lead {
                    Some(
                        div()
                            .w(px(16.))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .child(icon(n, 16., t.colors.danger))
                            .into_any_element(),
                    )
                } else {
                    self.render_menu_lead(&e.lead, cx)
                }
            } else {
                self.render_menu_lead(&e.lead, cx)
            };
            if let Some(on) = e.check {
                let cb = picker_checkbox(on, cx).into_any_element();
                lead = Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .flex_none()
                        .child(cb)
                        .children(lead)
                        .into_any_element(),
                );
            }
            // One row per frame is announced: the cursor's, on the level that has the keys.
            let cursor = i == sel && active;
            let said = match &e.hint {
                Hint::Count(1) => Some(i18n::t(i18n::MAC_LISTS_ONE_ISSUE).to_string()),
                Hint::Count(n) => Some(i18n::fill(i18n::t(i18n::MAC_LISTS_N_ISSUES), "n", n)),
                _ if e.mark => Some(i18n::t(i18n::MAC_LISTS_CURRENT).into()),
                _ if e.caret => Some(i18n::t(i18n::MAC_LISTS_SUBMENU).into()),
                _ => None,
            };
            let row = div()
                .id(("fxr", level * 1000 + i))
                .h(px(ROW_H))
                .flex_none()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(t.radii.md)
                .text_size(t.text.body)
                .text_color(color)
                .cursor_pointer()
                .when(hot, |d| d.bg(t.colors.popover_hover))
                .when(ui::probes_enabled(), |d| {
                    d.relative().child(ui::probe(format!("menu:{}", e.label)))
                })
                .on_mouse_move(cx.listener(move |this, ev: &gpui::MouseMoveEvent, _, cx| {
                    this.hover_menu_entry(level, i, ev.position, cx)
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.activate_menu_entry(act.clone(), window, cx)
                }))
                .children(lead)
                .child(
                    ui::truncate_with_tooltip(
                        ("menu-label", level * 1000 + i),
                        e.label.clone(),
                        t.text.body,
                    )
                    .flex_1(),
                )
                .child(match &e.hint {
                    Hint::None => div().into_any_element(),
                    Hint::Key(k) => div()
                        .text_size(t.text.small)
                        .font_family(ui::FONT_UI)
                        .text_color(t.colors.text_tertiary)
                        .child(k.clone())
                        .into_any_element(),
                    Hint::Count(n) => div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(n.to_string())
                        .into_any_element(),
                })
                .when(e.mark, |d| d.child(icon("check", 14., t.colors.text)))
                .when(e.caret, |d| {
                    d.child(icon("chevron-right", 12., t.colors.text_quaternary))
                });
            let key = match &e.hint {
                Hint::Key(k) => Some(k.clone()),
                _ => None,
            };
            out.push(
                ui::menu_entry(row, e.label.clone(), cursor, e.check)
                    .when_some(key, |d, k| d.aria_keyshortcuts(k))
                    .when_some(said, |d, said| d.aria_description(said))
                    .into_any_element(),
            );
        }
        out
    }

    /// Search row at the top of a menu: the typed text (or placeholder), caret and a key chip.
    pub(crate) fn render_menu_search(
        &self,
        text: &str,
        placeholder: &str,
        key: Option<&str>,
        focused: bool,
        cx: &App,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .h(px(36.))
            .flex_none()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.text.body)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .when(text.is_empty(), |d| {
                        d.when(focused, |d| {
                            d.child(div().w(px(1.)).h(px(14.)).bg(t.colors.accent).mr(px(1.)))
                        })
                        .text_color(t.colors.text_tertiary)
                        .child(placeholder.to_string())
                    })
                    .when(!text.is_empty(), |d| {
                        d.text_color(t.colors.text)
                            .child(text.to_string())
                            .child(div().w(px(1.)).h(px(14.)).bg(t.colors.accent).ml(px(1.)))
                    }),
            )
            .children(key.map(|k| {
                shortcut_chip(k.to_string(), cx)
                    .h(px(16.))
                    .min_w(px(16.))
                    .text_size(px(10.))
            }))
            .into_any_element()
    }

    pub(crate) fn render_menu_panel(
        &self,
        w: f32,
        search: Option<AnyElement>,
        rows: Vec<AnyElement>,
        id: &'static str,
        scroll: &gpui::ScrollHandle,
        cx: &App,
    ) -> gpui::Div {
        // The filter menu has one row per field: it may grow taller than the other menus.
        let filtering = self
            .fx
            .menu
            .as_ref()
            .is_some_and(|m| m.kind == MenuKind::Filter);
        let tallest = match id {
            "fx-root-list" if filtering => 660.,
            "fx-root-list" => 520.,
            _ => 344.,
        };
        popover_shell(w, cx)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| {
                ui::claim_right_click();
                cx.stop_propagation()
            })
            .children(search)
            .child(
                div()
                    .id(id)
                    .max_h(px(tallest))
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .children(rows)
                    .with_scrollbar_for(scroll),
            )
    }
}
