//! The files of the issue being written: the paperclip and one card per chosen file.
//! Owns: `attach_button`, `Tracklet::render_new_files`.
use super::*;
use crate::i18n;
use ui::{CardSpec, attach_card, card_btn};

pub(super) fn attach_button(cx: &mut Context<Tracklet>) -> impl IntoElement + use<> {
    let t = theme(cx);
    div()
        .id("create-attach")
        .pressable(i18n::t(i18n::MAC_LISTS_ATTACH_FILE))
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(t.colors.border_panel)
        .cursor_pointer()
        .hover_bg(t.colors.row_hover, px(14.))
        .child(icon("paperclip", 14., t.colors.text_tertiary))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_new_files(cx)))
}

impl Tracklet {
    /// `None` without files. Scrolls past three cards, so the modal keeps its footer.
    pub(super) fn render_new_files(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let files = self.create.as_ref().map(|c| c.files.clone())?;
        if files.is_empty() {
            return None;
        }
        let mut cards: Vec<AnyElement> = vec![];
        for (n, f) in files.into_iter().enumerate() {
            let spec = CardSpec {
                content_type: crate::attach::content_type_for(&f.name)
                    .unwrap_or_default()
                    .into(),
                name: f.name.into(),
                size: f.size,
                thumbnail: f.thumbnail,
                progress: None,
                error: None,
            };
            let remove = card_btn(("new-file-x", n as u64), "x", cx)
                .accessibility_label(i18n::t(i18n::MAC_SERVICES_REMOVE_ATTACHMENT))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_new_file(n, cx)),
                )
                .into_any_element();
            cards.push(
                attach_card(("new-file", n as u64), &spec, vec![remove], cx).into_any_element(),
            );
        }
        Some(
            div()
                .id("new-files")
                .max_h(px(168.))
                .overflow_y_scroll()
                .flex_none()
                .px(px(12.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(cards)
                .into_any_element(),
        )
    }
}
