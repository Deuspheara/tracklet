//! The preview of a notification about a document: its text, and a way to open it.
//! Owns: `render_inbox_document`.
use super::*;
use crate::i18n;

impl Tracklet {
    pub(super) fn render_inbox_document(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let found = self.sync.read(|c| {
            c.pool.get(ModelKind::Document, id).map(|r| {
                let content = match r.get("content") {
                    Some(Value::Bytes(b)) => b.clone(),
                    _ => vec![],
                };
                (r.str("title").to_string(), content)
            })
        });
        let Some((title, content)) = found else {
            return self.render_inbox_empty(cx);
        };
        let layout = crate::data::shown(&content);
        let open = button(
            "inbox-open-document",
            i18n::t(i18n::MAC_LISTS_OPEN_DOCUMENT),
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.set_view(View::Document(id), window, cx)
        }));
        div()
            .id("inbox-document")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p(px(24.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(14.))
            .child(open)
            .child(
                div()
                    .text_size(t.text.title)
                    .font_weight(FontWeight(600.))
                    .child(if title.is_empty() {
                        i18n::t(i18n::MAC_LISTS_UNTITLED).to_string()
                    } else {
                        title
                    }),
            )
            .child(ui::input::rich_read(&layout, "inbox-document-text", 20, cx))
            .into_any_element()
    }
}
