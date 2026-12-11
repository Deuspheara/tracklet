//! The Drafts page: saved drafts of new issues, to take up or throw away.
//!
//! Owns: `render_drafts`. Entry points: `View::Drafts` (sidebar, command menu).
//! Depends on: `app/actions/drafts.rs`.
use super::*;
use crate::i18n;
use crate::screens::empty_states::{Art, empty_block};
use ui::HoverRowExt as _;

impl Tracklet {
    pub(crate) fn render_drafts(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let drafts = self.drafts();
        if drafts.is_empty() {
            return empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_PAGES_NO_DRAFTS),
                Some(i18n::t(i18n::MAC_PAGES_SAVE_AN_ISSUE_YOU_ARE_WRITING).into()),
                vec![],
                false,
                cx,
            );
        }
        let mut rows = vec![];
        for (i, (id, data, at)) in drafts.into_iter().enumerate() {
            let title = match data.title.trim() {
                "" => i18n::t(i18n::MAC_PAGES_UNTITLED_DRAFT).to_string(),
                t => t.to_string(),
            };
            let team = self
                .lookup
                .team(data.team)
                .map_or(String::new(), |t| t.key.clone());
            let open = div()
                .id(("draft-row", i))
                .pressable(title.clone())
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .child(icon("square-pen", 16., t.colors.text_tertiary))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(format!("{team} · {}", ago(at))),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_draft(id, window, cx)
                }));
            let delete = ui::icon_btn(("draft-delete", i), "trash-2", cx)
                .accessibility_label(i18n::t(i18n::MAC_PAGES_DELETE_DRAFT))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.delete_draft(id, cx)),
                );
            rows.push(
                div()
                    .h(px(44.))
                    .flex_none()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .hover_row(cx)
                    .child(open)
                    .child(delete),
            );
        }
        div()
            .id("drafts")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(rows)
            .with_scrollbar()
            .into_any_element()
    }
}
