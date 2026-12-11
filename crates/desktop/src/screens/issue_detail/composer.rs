//! Comment composer at the end of the issue's activity.
//!
//! Owns: `Tracklet::render_comment_composer`.
//! Entry points: `render_comment_composer`.
//! Depends on: `ui::TextInput` comment editor.
use super::*;
use crate::i18n;
use gpui::Div;

use ui::TextInput;

impl Tracklet {
    /// Composer card: rich comment editor, attach button and send button.
    pub(crate) fn render_comment_composer(
        &self,
        comment: gpui::Entity<TextInput>,
        reply_to: Option<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        let can_send = !comment.read(cx).text().trim().is_empty();
        let comment_for_send = comment.clone();
        let to_type = comment.clone();

        div()
            .mx(px(-9.))
            // A press anywhere on the box starts typing, as one on its words does.
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                crate::app::focus_input(&to_type, window, cx);
                window.prevent_default();
            })
            .child(ui::trigger_bounds("composer-card"))
            .rounded(t.radii.lg)
            .bg(t.colors.raised)
            .border_1()
            .border_color(t.colors.border_subtle)
            .px(px(16.))
            .pt(px(13.))
            .pb(px(14.))
            .min_h(px(83.))
            .gap(px(4.))
            .flex()
            .flex_col()
            .text_size(px(14.))
            .children(reply_to.map(|name| {
                div()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(icon("reply", 14., t.colors.text_tertiary))
                    .child(i18n::fill(
                        i18n::t(i18n::MAC_ISSUES_REPLYING_TO),
                        "name",
                        name,
                    ))
                    .child(
                        icon_btn("cancel-reply", "x", cx)
                            .tooltip_with_shortcut(
                                i18n::t(i18n::MAC_ISSUES_CANCEL_REPLY),
                                Some("Esc"),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_reply(cx))),
                    )
            }))
            .child(comment)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        icon_btn("attach-comment", "paperclip", cx)
                            .tooltip_with_shortcut(
                                i18n::t(i18n::MAC_ISSUES_ATTACH_AFILE_TO_THE_ISSUE),
                                None,
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let Some(id) = this.detail.as_ref().map(|d| d.id) {
                                    this.pick_files(id, cx)
                                }
                            })),
                    )
                    .child(
                        div()
                            .id("send-comment")
                            .pressable(i18n::t(i18n::MAC_ISSUES_SEND_COMMENT))
                            .shadow_sm()
                            .size(px(28.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if can_send {
                                t.colors.accent
                            } else {
                                t.colors.control
                            })
                            .cursor_pointer()
                            .hover(|d| d.opacity(0.85))
                            .tooltip_with_shortcut(i18n::t(i18n::MAC_ISSUES_SEND), Some("⌘↵"))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                let _ = &comment_for_send;
                                this.submit_comment(cx);
                            }))
                            .child(icon(
                                "arrow-up",
                                14.,
                                if can_send {
                                    t.colors.accent_fg
                                } else {
                                    t.colors.text_secondary
                                },
                            )),
                    ),
            )
    }
}
