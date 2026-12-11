//! Sub-issues section of the issue detail: header with progress ring, draggable rows, inline composer.
//!
//! Owns: `Tracklet::render_sub_issues`.
//! Entry points: `render_sub_issues`.
//! Depends on: `state::SubRow`, `DragIssue` (reorder by drop; dropping a foreign issue makes it a sub-issue).
use super::*;
use crate::i18n;
use gpui::{Div, MouseDownEvent, Stateful};

impl Tracklet {
    /// Sub-issues block (`group("subs")`): header, rows, hover-revealed add row.
    pub(crate) fn render_sub_issues(
        &self,
        id: Uuid,
        subs: Vec<SubRow>,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        let done = subs.iter().filter(|s| s.kind == 3).count();
        let n_subs = subs.len();
        let section_btn =
            |d: Stateful<Div>| d.cursor_pointer().hover_bg(t.colors.row_hover, t.radii.sm);
        let sub_header = div()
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
            .child(i18n::t(i18n::MAC_ISSUES_SUB_ISSUES))
            .when(n_subs > 0, |d| {
                d.child(progress_ring(
                    "sub-progress",
                    done as f32 / n_subs as f32,
                    14.,
                    2.,
                    t.colors.accent,
                    t.colors.border_strong,
                ))
                .child(ui::motion::swap(
                    ("sub-count", id),
                    (done, n_subs),
                    ui::motion::Enter::count(),
                    div().child(format!("{done}/{n_subs}")),
                ))
            })
            .child(div().flex_1())
            .child(
                icon_btn("add-sub", "plus", cx)
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_ISSUES_ADD_SUB_ISSUE),
                        crate::keymap::shortcut_in("IssueDetail", "issue::AddSubIssue"),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_sub_composer(window, cx)
                    })),
            );
        let mut sub_rows: Vec<AnyElement> = vec![];
        for (i, s) in subs.into_iter().enumerate() {
            let n_labels = s.labels.len();
            let chips: Vec<Div> = s
                .labels
                .iter()
                .enumerate()
                .map(|(j, (n, c))| {
                    chip_lg(
                        n.clone(),
                        *c,
                        (j + 1 == n_labels && n_labels > 2).then_some(64.),
                        cx,
                    )
                })
                .collect();
            let (sid, stitle) = (s.id, s.title.clone());
            let row_group: gpui::SharedString = format!("sub-row-{i}").into();
            let row = section_btn(div().id(("sub", i)).pressable(s.title.clone()))
                .group(row_group.clone())
                .relative()
                .on_drag(DragIssue(sid, stitle), |d: &DragIssue, _p, _w, cx| {
                    cx.new(|_| Ghost(d.1.clone()))
                })
                .on_drop(cx.listener(move |this, d: &DragIssue, _w, cx| {
                    this.drop_on_sub_issue(id, d.0, Some(sid), cx)
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        this.open_context_menu(sid, ev.position, window, cx)
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(-1.))
                        .left(px(32.))
                        .right(px(12.))
                        .h(px(2.))
                        .rounded_full()
                        .group_drag_over::<DragIssue>(row_group.as_ref(), |d| {
                            d.bg(t.colors.accent)
                        }),
                )
                .h(px(metrics::SUB_ROW_H))
                .pl(px(32.))
                .pr(px(12.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(t.radii.md)
                .text_size(t.text.body)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text)
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.md)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_detail(s.id, window, cx)
                }))
                .child(status_pop(("sub", s.id), s.kind, s.color, 14.))
                .child(
                    ui::truncate_with_tooltip(
                        ("sub-title", s.id.as_u128() as usize),
                        s.title,
                        t.text.body,
                    )
                    .flex_1(),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .children(chips),
                )
                .children(
                    s.assignee
                        .map(|(n, agent)| avatar(&n, agent, 20.).into_any_element()),
                );
            sub_rows.push(row.into_any_element());
        }
        let (composing, sub_input) = self.detail.as_ref().map_or((false, None), |d| {
            (d.sub_composing, Some(d.sub_input.clone()))
        });
        let add_sub = if let (true, Some(input)) = (composing, sub_input) {
            div()
                .id("sub-composer")
                .h(px(metrics::SUB_ROW_H))
                .pl(px(32.))
                .pr(px(12.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(t.radii.sm)
                .bg(t.colors.row_hover)
                .text_size(t.text.body)
                .child(status_icon(0, t.colors.text_tertiary, 14.))
                .child(div().flex_1().min_w_0().overflow_hidden().child(input))
                .child(
                    div()
                        .flex_none()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_quaternary)
                        .child(i18n::t(i18n::MAC_ISSUES_ADD_DONE_HINT)),
                )
                .into_any_element()
        } else {
            section_btn(div().id("add-sub-inline"))
                .pressable(i18n::t(i18n::MAC_ISSUES_ADD_SUB_ISSUE))
                .opacity(0.)
                .group_hover("subs", |s| s.opacity(1.))
                .h(px(28.))
                .pl(px(32.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded_full()
                .text_size(t.text.body)
                .text_color(t.colors.text_tertiary)
                .child(icon("plus", 14., t.colors.text_tertiary))
                .child(i18n::t(i18n::MAC_ISSUES_ADD_SUB_ISSUE))
                .on_drop(cx.listener(move |this, d: &DragIssue, _w, cx| {
                    this.drop_on_sub_issue(id, d.0, None, cx)
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_sub_composer(window, cx)
                }))
                .into_any_element()
        };
        if n_subs == 0 && !composing {
            let add = add_first(cx)
                .on_drop(cx.listener(move |this, d: &DragIssue, _w, cx| {
                    this.drop_on_sub_issue(id, d.0, None, cx)
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_sub_composer(window, cx)
                }));
            return div()
                .mt(px(14.))
                .pb(px(14.))
                .flex()
                .border_b_1()
                .border_color(t.colors.border_subtle)
                .child(add);
        }
        div()
            .group("subs")
            .child(sub_header)
            .child(div().mt(px(3.)).flex().flex_col().children(sub_rows))
            .child(add_sub)
    }
}

/// "+ Add sub-issues", shown while there are none.
fn add_first(cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    div()
        .id("add-sub")
        .pressable(i18n::t(i18n::MAC_ISSUES_ADD_SUB_ISSUE))
        .relative()
        .child(ui::trigger_bounds("add-sub"))
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .cursor_pointer()
        .hover_bg(t.colors.row_hover, t.radii.pill)
        .text_size(t.text.body)
        .text_color(t.colors.text_tertiary)
        .tooltip_with_shortcut(
            i18n::t(i18n::MAC_ISSUES_ADD_SUB_ISSUE),
            crate::keymap::shortcut_in("IssueDetail", "issue::AddSubIssue"),
        )
        .child(icon("plus", 14., t.colors.text_tertiary))
        .child(i18n::t(i18n::MAC_ISSUES_ADD_SUB_ISSUES))
}
