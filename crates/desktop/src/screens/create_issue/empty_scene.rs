//! Empty Active-tab scene painted behind the create modal when the list is empty.
//!
//! Owns: `Tracklet::render_empty_active_scene`.
//! Entry points: `empty_active_scene`.
//! Depends on: `create_issue`.
use super::*;

impl Tracklet {
    /// The backdrop the create modal sits on when the list behind it is empty: the Active-tab empty
    /// state (illustration, title, copy, actions). Painted over the list's own placeholder.
    pub(crate) fn render_empty_active_scene(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.items.is_empty() || !matches!(self.view, View::Team(_)) {
            return None;
        }
        let t = theme(cx);
        let ring = |c: Hsla| {
            div()
                .size(px(36.))
                .rounded_full()
                .border_2()
                .border_color(c)
        };
        Some(
            div()
                .absolute()
                .left(px(metrics::SIDEBAR_W))
                // Under the title bar, the location bar and the view bar.
                .top(px(metrics::TITLE_BAR_H + 2. * metrics::BAR_H + 1.))
                .right_0()
                .bottom_0()
                .bg(t.colors.canvas)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(336.))
                        .mt(px(68.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .pb(px(4.))
                                .child(ring(t.colors.text_quaternary))
                                .child(ring(t.colors.text_quaternary)),
                        )
                        .child(
                            div()
                                .text_size(t.text.title)
                                .font_weight(FontWeight(500.))
                                .text_color(t.colors.text_secondary)
                                .child("Active issues"),
                        )
                        .child(
                            div()
                                .text_size(t.text.body)
                                .line_height(px(18.))
                                .text_color(t.colors.text_tertiary)
                                .child("Active issues represent work that is currently in flight or should be worked on next. There are currently no active issues in this team. Once an issue moves to the Todo or In Progress state, it will show up here."),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .pt(px(8.))
                                .child(
                                    div()
                                        .h(px(28.))
                                        .px(px(10.))
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .rounded_full()
                                        .bg(t.colors.accent)
                                        .text_size(t.text.small)
                                        .font_weight(FontWeight(500.))
                                        .text_color(t.colors.accent_fg)
                                        .child("Create new issue")
                                        .child(shortcut_chip("C", cx)),
                                )
                                .child(
                                    div()
                                        .h(px(28.))
                                        .px(px(10.))
                                        .flex()
                                        .items_center()
                                        .rounded_full()
                                        .bg(t.colors.control)
                                        .border_1()
                                        .border_color(t.colors.border_subtle)
                                        .text_size(t.text.small)
                                        .font_weight(FontWeight(500.))
                                        .text_color(t.colors.text)
                                        .child("Documentation"),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
