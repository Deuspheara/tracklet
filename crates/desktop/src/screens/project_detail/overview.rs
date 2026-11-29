//! Project overview tab: properties, progress chart and activity document.
//! Owns: `render_project_overview` (chips live in `overview_chips`).
//! Depends on: `projects::PRow`, `ui` chart components.
use super::*;
use crate::screens::shared::layout_probe::{lq_block, lq_container};

impl Tracklet {
    /// Overview tab: properties, progress chart and activity.
    pub(super) fn render_project_overview(
        &mut self,
        p: &PRow,
        rail: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = p.id;
        let td = today();
        let chips = self.overview_chips(p, cx);
        let menu = self.render_pd_menu(id, cx);
        let home = crate::app::DocHome {
            project: Some(id),
            ..Default::default()
        };
        let documents = self.render_document_resources("pd-docs", home, cx);
        let ids = self.project_issue_ids(id);
        let ms_rows = self.milestone_rows(id);
        let updates = self.project_updates(id);
        let (start, end) = match (p.start, p.target) {
            (Some(s), Some(e)) if e > s => (s, e),
            (Some(s), _) => (s, (s + 28).max(td)),
            (None, Some(e)) => ((e - 28).min(td), e),
            _ => (td - 14, td + 14),
        };
        let series = self.series_for(&ids, start, end);
        let scope = series.scope.last().copied().unwrap_or(0.) as usize;
        // recent activity: newest issues of the project
        let recent: Vec<(String, String, i64)> = self.sync.read(|c| {
            let mut v: Vec<(String, String, i64)> = ids
                .iter()
                .filter_map(|i| c.pool.get(ModelKind::Issue, *i))
                .map(|r| {
                    (
                        self.lookup.identifier(r),
                        r.str("title").to_string(),
                        r.int("created_at"),
                    )
                })
                .collect();
            v.sort_by_key(|x| -x.2);
            v.truncate(4);
            v
        });
        let section = |label: &'static str, extra: Option<AnyElement>| {
            div()
                .mt(px(32.))
                .mb(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .text_size(t.text.body)
                .font_weight(FontWeight(600.))
                .text_color(t.colors.text)
                .child(label)
                .children(extra)
                .children(lq_block("pd-overview", format!("section-{label}")))
        };
        let col =
            div()
                .w_full()
                .min_w_0()
                .max_w(px(metrics::CONTENT_MAX))
                .px(px(24.))
                .pt(px(40.))
                .pb(px(48.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .children(lq_block("pd-overview", "title"))
                        .child(
                            div()
                                .flex_none()
                                .child(self.project_glyph(p.icon, p.color, 32.)),
                        )
                        .child(
                            div()
                                .id("pd-name")
                                .pressable(format!("{}, edit", p.name))
                                .min_w_0()
                                .flex_1()
                                .cursor_pointer()
                                .rounded(t.radii.md)
                                .hover_bg(t.colors.row_hover, t.radii.md)
                                .font_family(ui::FONT_DISPLAY)
                                .text_size(px(22.))
                                .line_height(px(28.))
                                .font_weight(FontWeight(600.))
                                .text_color(t.colors.text)
                                .child(p.name.clone())
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.open_project_dialog(Some(id), window, cx)
                                })),
                        ),
                )
                .child(
                    div()
                        .mt(px(8.))
                        .children(lq_block("pd-overview", "summary"))
                        .text_size(px(15.))
                        .text_color(if p.summary.is_empty() {
                            t.colors.text_quaternary
                        } else {
                            t.colors.text_tertiary
                        })
                        .child(if p.summary.is_empty() {
                            "Add a short summary…".to_string()
                        } else {
                            p.summary.clone()
                        }),
                )
                .child(
                    div()
                        .mt(px(20.))
                        .relative()
                        .children(lq_block("pd-overview", "chips"))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.))
                                .children(chips),
                        )
                        .children(menu),
                )
                .child(section(
                    "Milestones",
                    Some(
                        div()
                            .id("pd-ms-link")
                            .pressable("View all milestones")
                            .cursor_pointer()
                            .text_size(t.text.small)
                            .font_weight(FontWeight(400.))
                            .text_color(t.colors.text_tertiary)
                            .hover(|d| d.text_color(t.colors.text))
                            .child("View all")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.proj.tab = DetailTab::Milestones;
                                cx.notify();
                            }))
                            .into_any_element(),
                    ),
                ))
                .children(if ms_rows.is_empty() {
                    vec![
                        div()
                            .h(px(36.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .px(px(2.))
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(diamond(14., None, t.colors.text_quaternary))
                            .child("No milestones yet")
                            .into_any_element(),
                    ]
                } else {
                    ms_rows
                        .iter()
                        .take(4)
                        .enumerate()
                        .map(|(i, m)| {
                            let done = m.completed_at.is_some();
                            div()
                                .id(("pd-ms", i))
                                .children(lq_block("pd-overview", format!("ms-{i}")))
                                .min_h(px(36.))
                                .py(px(4.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .px(px(2.))
                                .text_size(t.text.small)
                                .child(diamond(
                                    14.,
                                    done.then_some(t.colors.accent),
                                    if done {
                                        t.colors.accent
                                    } else {
                                        t.colors.text_tertiary
                                    },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_color(t.colors.text)
                                        .child(m.name.clone()),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .text_color(t.colors.text_tertiary)
                                        .child(m.target.map_or(String::new(), fmt_day)),
                                )
                                .child(div().flex_none().child(progress_bar(
                                    "overview-progress",
                                    m.frac(),
                                    64.,
                                    4.,
                                    cx,
                                )))
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(36.))
                                        .text_right()
                                        .text_color(t.colors.text_tertiary)
                                        .child(format!("{}%", (m.frac() * 100.).round() as i64)),
                                )
                                .into_any_element()
                        })
                        .collect()
                })
                .child(section(
                    "Updates",
                    Some(
                        div()
                            .id("pd-new-update")
                            .pressable("New update")
                            .cursor_pointer()
                            .text_size(t.text.small)
                            .font_weight(FontWeight(400.))
                            .text_color(t.colors.text_tertiary)
                            .hover(|d| d.text_color(t.colors.text))
                            .child("New update")
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_update_dialog(id, window, cx)
                            }))
                            .into_any_element(),
                    ),
                ))
                .children(if updates.is_empty() {
                    vec![div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child("No updates yet. Post one to tell everyone how the project is going.")
                    .into_any_element()]
                } else {
                    updates
                        .iter()
                        .take(5)
                        .enumerate()
                        .map(|(i, u)| {
                            let who = self.lookup.user_name(u.author);
                            div()
                                .id(("pd-update", i))
                                .children(lq_block("pd-overview", format!("update-{i}")))
                                .py(px(10.))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .border_b_1()
                                .border_color(t.colors.border_subtle)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .text_size(t.text.small)
                                        .child(avatar(&who, false, 16.))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .font_weight(FontWeight(500.))
                                                .text_color(t.colors.text)
                                                .child(who),
                                        )
                                        .child(health_pill(u.health, cx))
                                        .child(div().flex_1())
                                        .child(
                                            div()
                                                .flex_none()
                                                .text_color(t.colors.text_tertiary)
                                                .child(ago(u.at)),
                                        ),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .max_h(px(96.))
                                        .overflow_hidden()
                                        .text_size(t.text.body)
                                        .text_color(t.colors.text_secondary)
                                        .child(ui::read_text(
                                            ("pd-update-body", u.at as u64),
                                            ui::read_order(u.at),
                                            u.body.clone(),
                                        )),
                                )
                                .into_any_element()
                        })
                        .collect()
                })
                .child(div().mt(px(32.)).child(documents))
                .child(section("Progress", None))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x(px(16.))
                        .gap_y(px(6.))
                        .child(legend("Scope", scope, t.colors.text_tertiary, cx))
                        .child(legend("Started", p.started, t.colors.warn, cx))
                        .child(legend("Completed", p.done, t.colors.accent, cx)),
                )
                .child(
                    div()
                        .mt(px(12.))
                        .children(lq_block("pd-overview", "chart"))
                        .p(px(12.))
                        .rounded(t.radii.lg)
                        .border_1()
                        .border_color(t.colors.border_subtle)
                        .child(scope_chart(series, 640., 160., cx)),
                )
                .child(section("Activity", None))
                .children(if recent.is_empty() {
                    vec![
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child("No activity yet. Issues added to this project show up here.")
                            .into_any_element(),
                    ]
                } else {
                    recent
                        .into_iter()
                        .enumerate()
                        .map(|(i, (ident, title, at))| {
                            div()
                                .id(("pd-act", i))
                                .children(lq_block("pd-overview", format!("act-{i}")))
                                .h(px(32.))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(t.text.small)
                                .text_color(t.colors.text_tertiary)
                                .child(icon("plus", 12., t.colors.text_quaternary))
                                .child(div().flex_none().child(format!("{ident} added")))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_color(t.colors.text_secondary)
                                        .child(title),
                                )
                                .child(div().flex_none().child(ago(at)))
                                .into_any_element()
                        })
                        .collect()
                })
                .children(rail);
        div()
            .id("pd-overview")
            .children(lq_container("pd-overview"))
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            // A stretched column would be as tall as the window, leaving nothing to scroll.
            .items_start()
            .child(col)
            .with_scrollbar()
            .into_any_element()
    }
}
