//! Palette input header: the context pill showing what the palette acts on.
//!
//! Owns: `Tracklet::render_context_pill`.
//! Entry points: `context_pill`.
//! Depends on: `sync` pool.
use super::*;

impl Tracklet {
    /// "HBR-1 · Set up the staging venue" pill showing what the palette acts on.
    pub(crate) fn render_context_pill(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx);
        let id = *self.targets().first()?;
        let (ident, title) = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .map(|r| (self.lookup.identifier(r), r.str("title").to_string()))
        })?;
        Some(
            div()
                .h(px(36.))
                .px(px(12.))
                .pt(px(4.))
                .flex()
                .items_center()
                .child(
                    div()
                        .h(px(22.))
                        .max_w(px(360.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded_full()
                        .bg(t.colors.popover_hover)
                        .text_size(t.text.micro)
                        .child(
                            div()
                                .flex_none()
                                .text_color(t.colors.text_tertiary)
                                .child(format!("{ident} ·")),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(t.colors.text_secondary)
                                .child(title),
                        )
                        .child(icon("x", 10., t.colors.text_tertiary)),
                )
                .into_any_element(),
        )
    }
}
