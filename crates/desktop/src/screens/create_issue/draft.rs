//! The composer's draft controls: "Save as draft", and the question asked on closing.
//!
//! Owns: `render_save_draft`, `render_close_question`. Depends on: `app/actions/drafts.rs`.
use super::*;

impl Tracklet {
    pub(super) fn render_save_draft(&self, cx: &mut Context<Self>) -> AnyElement {
        button(
            "create-save-draft",
            "Save as draft",
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.save_draft(window, cx)))
        .into_any_element()
    }

    pub(super) fn render_close_question(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let held = self.create.as_ref().map(|c| c.ask_focus.clone());
        div()
            .when_some(held, |d, h| d.track_focus(&h))
            .px(px(16.))
            .py(px(10.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .border_t_1()
            .border_color(t.colors.border_subtle)
            .bg(t.colors.group_header)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(t.text.small)
                    .text_color(t.colors.text)
                    .child("Keep what you wrote?"),
            )
            .child(
                button("draft-keep", "Keep writing", BtnKind::Secondary, false, cx).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.keep_writing(window, cx)),
                ),
            )
            .child(
                button("draft-discard", "Discard", BtnKind::Danger, false, cx).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.discard_composer(window, cx)
                    }),
                ),
            )
            .child(
                button("draft-save", "Save draft", BtnKind::Primary, false, cx).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.save_draft(window, cx)),
                ),
            )
            .into_any_element()
    }
}
