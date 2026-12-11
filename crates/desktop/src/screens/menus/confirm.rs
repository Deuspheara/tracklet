//! Delete confirmation dialog shown by the context menu.
//!
//! Owns: `render_confirm_dialog`.
//! Entry points: called from `filters::render_menu_overlay` for `MenuKind::Confirm`.
//! Depends on: `filters` (`close_menu`, `activate_menu_entry`).
use super::*;
use crate::i18n;
use gpui::MouseDownEvent;

impl Tracklet {
    /// Centered "Delete N issues?" dialog (Enter confirms, Esc cancels).
    pub(crate) fn render_confirm_dialog(&mut self, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let question = if n == 1 {
            i18n::t(i18n::MAC_SHELL_DELETE_ISSUE).to_string()
        } else {
            i18n::fill(i18n::t(i18n::MAC_SHELL_DELETE_ISSUES), "count", n)
        };
        let btn = |id: &'static str, label: &'static str, primary: bool| {
            div()
                .id(id)
                .h(px(28.))
                .px(px(12.))
                .flex()
                .items_center()
                .rounded_full()
                .text_size(t.text.body)
                .font_weight(FontWeight(500.))
                .cursor_pointer()
                .when(primary, |d| {
                    d.bg(t.colors.danger).text_color(t.colors.accent_fg)
                })
                .when(!primary, |d| {
                    d.bg(t.colors.popover_field)
                        .border_1()
                        .border_color(t.colors.border_strong)
                        .text_color(t.colors.text_secondary)
                })
                .child(label)
        };
        let focus = self.fx.focus.clone();
        deferred(shared::presence::exit_fade(
            div()
                .id("fx-confirm")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(220.))
                .key_context("FxMenu")
                .track_focus(&focus)
                .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                    this.on_menu_key(ev, window, cx)
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_menu(window, cx)),
                )
                .child(scrim(t.colors.overlay, "fx-confirm-scrim"))
                .child(ui::enter(
                    div()
                        .w(px(400.))
                        .p(px(16.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .rounded(t.radii.xl)
                        .bg(t.colors.popover)
                        .border_1()
                        .border_color(t.colors.border_strong)
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .text_size(t.text.title)
                                .font_weight(FontWeight(600.))
                                .text_color(t.colors.text)
                                .child(question),
                        )
                        .child(
                            div()
                                .text_size(t.text.body)
                                .text_color(t.colors.text_tertiary)
                                .child(i18n::t(i18n::MAC_SHELL_IT_LEAVES_EVERY_LIST_THE_TEAM)),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(8.))
                                .child(
                                    btn(
                                        "fx-confirm-cancel",
                                        i18n::t(i18n::MAC_SHELL_CANCEL),
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, window, cx| {
                                            this.close_menu(window, cx)
                                        },
                                    )),
                                )
                                .child(
                                    btn("fx-confirm-ok", i18n::t(i18n::MAC_SHELL_DELETE), true)
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.delete_confirmed_issues(window, cx)
                                            },
                                        )),
                                ),
                        ),
                    "fx-confirm-panel",
                    ui::motion::SLOW,
                    |el, d| el.opacity(d).mt(px(6. * (1. - d))),
                )),
            "fx-confirm-exit",
        ))
        .with_priority(25)
        .into_any_element()
    }
}
