//! Relations section of the issue detail: blocks / blocked by / related / duplicate rows with remove.
//!
//! Owns: `RelRow`, `Tracklet::collect_relation_rows`, `render_relations`.
//! Entry points: `render_relations` (called from `issue_detail::render_issue_detail`).
//! Depends on: `app::relations_of` (reverse display), `PickerKind::RelationType`.
use super::*;
use crate::i18n;
use gpui::{Div, MouseDownEvent};

/// One relation as shown on the open issue.
pub(crate) struct RelRow {
    pub rel_id: Uuid,
    pub kind: RelKind,
    pub other: Uuid,
    pub ident: String,
    pub title: String,
    pub state_kind: i64,
    pub color: Hsla,
}

impl Tracklet {
    /// Relations of `id` with the other issue's identifier, title and state resolved.
    pub(crate) fn collect_relation_rows(&self, id: Uuid, l: &Lookup, t: &Theme) -> Vec<RelRow> {
        let rels = self.relations_of(id);
        self.sync.read(|c| {
            rels.into_iter()
                .filter_map(|(rel_id, kind, other)| {
                    let r = c.pool.get(ModelKind::Issue, other)?;
                    let st = r.id_field("state_id").and_then(|s| l.states.get(&s));
                    Some(RelRow {
                        rel_id,
                        kind,
                        other,
                        ident: l.identifier(r),
                        title: r.str("title").to_string(),
                        state_kind: st.map_or(1, |s| s.kind),
                        color: st.map_or(t.colors.text_tertiary, |s| s.color),
                    })
                })
                .collect()
        })
    }

    /// Relations block (empty when there are none; add one with `R`, the link button or the palette).
    pub(crate) fn render_relations(&self, rows: Vec<RelRow>, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        if rows.is_empty() {
            return div();
        }
        let header = div()
            .mt(px(10.))
            .h(px(36.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_tertiary)
            .child(icon("chevron-down", 12., t.colors.text_quaternary))
            .child(i18n::t(i18n::MAC_ISSUES_RELATIONS))
            .child(div().flex_1())
            .child(
                icon_btn("add-relation", "plus", cx)
                    .child(ui::trigger_bounds("add-relation"))
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_ISSUES_ADD_RELATION),
                        crate::keymap::shortcut_in("IssueDetail", "issue::AddRelation"),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_picker(PickerKind::RelationType, window, cx)
                    })),
            );
        let list = rows.into_iter().enumerate().map(|(i, r)| {
            let (other, rel_id) = (r.other, r.rel_id);
            let group: gpui::SharedString = format!("rel-{i}").into();
            div()
                .id(("rel-row", i))
                .pressable(format!("{} {} {}", r.kind.shown_label(), r.ident, r.title))
                .group(group.clone())
                .h(px(metrics::SUB_ROW_H))
                .pl(px(32.))
                .pr(px(12.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded_full()
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.pill)
                .text_size(t.text.body)
                .text_color(t.colors.text)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_detail(other, window, cx)
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        this.open_context_menu(other, ev.position, window, cx)
                    }),
                )
                .child(
                    div()
                        .w(px(108.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(t.text.small)
                        .text_color(if r.kind == RelKind::BlockedBy {
                            t.colors.warn
                        } else {
                            t.colors.text_tertiary
                        })
                        .child(icon(r.kind.icon(), 14., t.colors.text_tertiary))
                        .child(r.kind.shown_label()),
                )
                .child(status_pop(("rel", r.rel_id), r.state_kind, r.color, 14.))
                .child(
                    div()
                        .flex_none()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .font_features(ui::tabular_digits())
                        .child(r.ident),
                )
                .child(
                    ui::truncate_with_tooltip(
                        ("rel-title", r.rel_id.as_u128() as usize),
                        r.title,
                        t.text.body,
                    )
                    .flex_1()
                    .font_weight(FontWeight(500.)),
                )
                .child(
                    icon_btn(("rel-remove", i), "x", cx)
                        .opacity(0.)
                        .group_hover(group, |s| s.opacity(1.))
                        .tooltip_with_shortcut(i18n::t(i18n::MAC_ISSUES_REMOVE_RELATION), None)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.remove_relation(rel_id, cx)
                        })),
                )
        });
        div()
            .child(header)
            .child(div().mt(px(3.)).flex().flex_col().children(list))
    }
}
