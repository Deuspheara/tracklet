//! One comment of the inbox preview: author, time, text and its reaction chips.
//! Owns: `Tracklet::render_preview_comment`.
//! Depends on: `shared::reactions` (chips, add button, picker), `shared::comment_anchor`.
//! Not allowed: editing or replying (open the issue for that).
use super::*;
use crate::data::ReactionGroup;
use crate::i18n;
use crate::screens::shared::comment_anchor::comment_anchor;
use crate::screens::shared::reactions::{ReactionBar, header_anchor};
use gpui::SharedString;

impl Tracklet {
    /// Comment card of the preview pane, anchored so a notification can scroll to it.
    pub(super) fn render_preview_comment(
        &self,
        cm: &Row,
        groups: &[ReactionGroup],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let l = &self.lookup;
        let cid = cm.id;
        let u = cm.id_field("author_id").and_then(|a| l.users.get(&a));
        let name = u.map_or(i18n::t(i18n::MAC_LISTS_SOMEONE).to_string(), |u| {
            u.name.clone()
        });
        let body = match cm.get("body") {
            Some(Value::Bytes(b)) => crate::data::shown(b).text.clone(),
            _ => String::new(),
        };
        let bar = ReactionBar {
            issue: cm.id_field("issue_id").unwrap_or_default(),
            comment: Some(cid),
            groups,
        };
        let chips = self.render_reaction_bar(bar, l, cx);
        let chip_row = (!chips.is_empty()).then(|| {
            div()
                .mt(px(8.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .children(chips)
                .child(self.add_reaction_button(format!("react-row-{cid}"), Some(cid), cx))
        });
        let group: SharedString = format!("pv-comment-{cid}").into();
        let picking = self
            .reaction_picker()
            .is_some_and(|p| p.anchor.as_ref() == header_anchor(cid));
        let react = self
            .add_reaction_button(header_anchor(cid), Some(cid), cx)
            .when(!picking, |d| {
                d.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.))
            });
        let anchor = comment_anchor(
            cid,
            self.nav.links.scroll.as_ref(),
            &self.inbox_ui.preview_scroll,
        );
        div()
            .group(group)
            .mx(px(-9.))
            .my(px(4.))
            .p(px(16.))
            .flex()
            .flex_col()
            .rounded(t.radii.lg)
            .bg(t.colors.raised)
            .border_1()
            .border_color(t.colors.border_subtle)
            .children(anchor)
            .child(
                div()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(avatar(&name, u.is_some_and(|u| u.is_agent), 20.))
                    .child(
                        div()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(ago_long(cm.int("created_at"))),
                    )
                    .child(div().flex_1())
                    .child(react),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .child(ui::read_text(
                        crate::screens::settings::eid("pv-comment-text", cid),
                        ui::read_order(cm.int("created_at")),
                        body,
                    )),
            )
            .children(chip_row)
            .into_any_element()
    }
}
