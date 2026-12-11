//! Project milestones tab: create / edit / reorder / complete, progress per milestone and the
//! project's issues grouped under their milestone (plus an "No milestone" group).
//! Owns: `render_project_milestones`.
//! Depends on: `data` (rows and mutations), `dialogs` (create / edit).
use super::data::MsRow;
use super::*;
use crate::i18n;
use std::collections::BTreeSet;

impl Tracklet {
    /// Issue row inside a milestone group.
    fn ms_issue_row(
        &self,
        key: (&'static str, usize),
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let Some((ident, title, kind)) = self.sync.read(|c| {
            c.pool.get(ModelKind::Issue, id).map(|r| {
                let kind = r
                    .id_field("state_id")
                    .and_then(|s| self.lookup.states.get(&s))
                    .map_or(1, |s| s.kind);
                (self.lookup.identifier(r), r.str("title").to_string(), kind)
            })
        }) else {
            return div().into_any_element();
        };
        div()
            .id(key)
            .pressable(format!("{ident} {title}"))
            .h(px(32.))
            .pl(px(36.))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .rounded(t.radii.md)
            .hover_bg(t.colors.row_hover, t.radii.md)
            .text_size(t.text.small)
            .child(status_icon(kind, t.status_color(kind), 14.))
            .child(
                div()
                    .w(px(64.))
                    .flex_none()
                    .text_color(t.colors.text_tertiary)
                    .child(ident),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(t.colors.text)
                    .child(title),
            )
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_detail(id, window, cx)
                }),
            )
            .into_any_element()
    }

    fn ms_icon_btn(
        &self,
        key: (&'static str, usize),
        name: &'static str,
        tip_text: &'static str,
        cx: &mut Context<Self>,
    ) -> ui::Button {
        let t = theme(cx);
        ui::Button::new(key)
            .line_height(gpui::phi())
            .size(px(24.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover_bg(t.colors.row_hover, t.radii.pill)
            .tooltip_with_shortcut(tip_text, None)
            .child(icon(name, 14., t.colors.text_tertiary))
    }

    fn ms_block(&mut self, i: usize, m: &MsRow, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let (id, project) = (m.id, m.project);
        let complete = m.completed_at.is_some();
        let overdue = !complete && m.target.is_some_and(|d| d < today());
        let mut issues = vec![];
        for (j, iid) in m.issues.iter().enumerate() {
            issues.push(self.ms_issue_row(("ms-issue", i * 1000 + j), *iid, cx));
        }
        div()
            .id(("ms-block", i))
            .flex()
            .flex_col()
            .pb(px(8.))
            .child(
                div()
                    .id(("ms-head", i))
                    .h(px(40.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(t.radii.md)
                    .group("ms-row")
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .child(
                        div()
                            .id(("ms-done", i))
                            .pressable_toggled(
                                i18n::t(i18n::MAC_PROJECTS_MILESTONE_COMPLETE),
                                complete,
                            )
                            .cursor_pointer()
                            .rounded_full()
                            .hover_bg(t.colors.row_hover, px(12.))
                            .flex_none()
                            .tooltip_with_shortcut(
                                if complete {
                                    i18n::t(i18n::MAC_PROJECTS_REOPEN)
                                } else {
                                    i18n::t(i18n::MAC_PROJECTS_COMPLETE)
                                },
                                None,
                            )
                            .child(diamond(
                                16.,
                                complete.then_some(t.colors.accent),
                                if complete {
                                    t.colors.accent
                                } else {
                                    t.colors.text_tertiary
                                },
                            ))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.toggle_milestone_done(id, cx)
                            })),
                    )
                    .child(
                        div()
                            .id(("ms-name", i))
                            .pressable(m.name.clone())
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .cursor_pointer()
                            .rounded(t.radii.md)
                            .hover_bg(t.colors.row_hover, t.radii.md)
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(m.name.clone())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_milestone_dialog(project, Some(id), window, cx)
                            })),
                    )
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_size(t.text.small)
                            .text_color(if overdue {
                                t.colors.danger
                            } else {
                                t.colors.text_tertiary
                            })
                            .child(
                                m.target
                                    .map_or(i18n::t(i18n::MAC_PROJECTS_NO_TARGET).into(), fmt_day),
                            ),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(8.))
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(progress_bar("milestone-progress", m.frac(), 96., 4., cx))
                            .child(
                                div()
                                    .w(px(36.))
                                    .text_right()
                                    .child(format!("{}%", (m.frac() * 100.).round() as i64)),
                            )
                            .child(
                                div()
                                    .w(px(48.))
                                    .text_right()
                                    .child(format!("{}/{}", m.done, m.total)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(px(2.))
                            .child(
                                self.ms_icon_btn(
                                    ("ms-up", i),
                                    "chevron-up",
                                    i18n::t(i18n::MAC_PROJECTS_MOVE_UP),
                                    cx,
                                )
                                .when(i == 0, |d| d.opacity(0.3))
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        this.move_milestone(project, id, -1, cx)
                                    },
                                )),
                            )
                            .child(
                                self.ms_icon_btn(
                                    ("ms-down", i),
                                    "chevron-down",
                                    i18n::t(i18n::MAC_PROJECTS_MOVE_DOWN),
                                    cx,
                                )
                                .when(last, |d| d.opacity(0.3))
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        this.move_milestone(project, id, 1, cx)
                                    },
                                )),
                            ),
                    ),
            )
            .children(issues)
            .into_any_element()
    }

    /// Milestones tab of a project.
    pub(super) fn render_project_milestones(
        &mut self,
        project: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let rows = self.milestone_rows(project);
        let linked: BTreeSet<Uuid> = rows.iter().flat_map(|m| m.issues.iter().copied()).collect();
        let loose: Vec<Uuid> = {
            let mut v: Vec<Uuid> = self
                .project_issue_ids(project)
                .into_iter()
                .filter(|i| !linked.contains(i))
                .collect();
            v.sort();
            v
        };
        let n = rows.len();
        let mut blocks: Vec<AnyElement> = vec![];
        for (i, m) in rows.iter().enumerate() {
            blocks.push(self.ms_block(i, m, i + 1 == n, cx));
        }
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .mb(px(12.))
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pd-milestones-title".to_string()))
            })
            .child(
                div()
                    .text_size(t.text.title)
                    .font_weight(FontWeight(600.))
                    .text_color(t.colors.text)
                    .child(i18n::t(i18n::MAC_PROJECTS_MILESTONES)),
            )
            .child(
                button(
                    "ms-new",
                    i18n::t(i18n::MAC_PROJECTS_NEW_MILESTONE),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_milestone_dialog(project, None, window, cx)
                })),
            );
        let body: Vec<AnyElement> = if rows.is_empty() {
            vec![
                div()
                    .py(px(48.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .child(diamond(24., None, t.colors.text_quaternary))
                    .child(
                        div()
                            .text_size(t.text.title)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(i18n::t(i18n::MAC_PROJECTS_NO_MILESTONES_YET)),
                    )
                    .child(
                        div()
                            .max_w(px(360.))
                            .text_center()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(i18n::t(i18n::MAC_PROJECTS_MILESTONES_HINT)),
                    )
                    .into_any_element(),
            ]
        } else {
            blocks
        };
        let mut loose_rows = vec![];
        for (j, iid) in loose.iter().enumerate() {
            loose_rows.push(self.ms_issue_row(("ms-loose", j), *iid, cx));
        }
        div()
            .id("pd-milestones")
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pd-milestones".to_string()))
            })
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            // A stretched column would be as tall as the window, leaving nothing to scroll.
            .items_start()
            .child(
                div()
                    .w_full()
                    .max_w(px(metrics::CONTENT_MAX))
                    .px(px(24.))
                    .pt(px(32.))
                    .pb(px(48.))
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(body)
                    .when(!loose_rows.is_empty(), |d| {
                        d.child(
                            div()
                                .mt(px(16.))
                                .mb(px(4.))
                                .px(px(12.))
                                .text_size(t.text.small)
                                .font_weight(FontWeight(500.))
                                .text_color(t.colors.text_secondary)
                                .child(i18n::fill(
                                    i18n::t(i18n::MAC_PROJECTS_NO_MILESTONE_COUNT),
                                    "n",
                                    loose_rows.len(),
                                )),
                        )
                        .children(loose_rows)
                    }),
            )
            .with_scrollbar()
            .into_any_element()
    }
}
