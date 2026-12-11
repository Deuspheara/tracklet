//! Cycle detail page: issue list plus the stats side panel.
//! Owns: `render_cycle_detail`.
//! Depends on: `state`, `scope_chart`.
use super::*;
use crate::i18n;

impl Tracklet {
    // ------------------------------------------------------------------ detail
    /// Cycle detail page: issues plus the stats panel.
    pub(crate) fn render_cycle_detail(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(r) = self.cycle_rows().into_iter().find(|r| r.id == id) else {
            return div().flex_1().into_any_element();
        };
        let s = self.cycle_series(&r);
        let scope = s.scope.last().copied().unwrap_or(0.) as usize;
        // The insights panel takes the place of the cycle panel while it shows.
        let panel_open = self.proj.panel && !self.insights_showing();
        let panel_button = ui::bar_button("cyc-panel", "panel-right", self.proj.panel, cx)
            .tooltip_with_shortcut(i18n::t(i18n::MAC_CYCLES_SHOW_OR_HIDE_THE_CYCLE_PANEL), None)
            .child(ui::trigger_bounds("cyc-panel"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.proj.panel = !this.proj.panel;
                cx.notify();
            }))
            .into_any_element();
        let top = self.render_view_bar(None, vec![panel_button], cx);
        let filter_bar = self.render_filter_bar(cx);
        let issues = self.render_issues(cx);
        // assignee breakdown
        let mut by_user: Vec<(String, usize, usize)> = vec![];
        {
            let l = self.lookup.clone();
            let mut m: HashMap<Option<Uuid>, (usize, usize)> = HashMap::new();
            self.sync.read(|c| {
                for iid in &r.issues {
                    let Some(row) = c.pool.get(ModelKind::Issue, *iid) else {
                        continue;
                    };
                    if !matches!(row.get("archived_at"), Some(Value::Null)) {
                        continue;
                    }
                    let kind = row
                        .id_field("state_id")
                        .and_then(|s| l.states.get(&s))
                        .map_or(1, |s| s.kind);
                    if kind == STATE_CANCELED {
                        continue;
                    }
                    let e = m.entry(row.id_field("assignee_id")).or_default();
                    e.1 += 1;
                    if kind == STATE_DONE {
                        e.0 += 1;
                    }
                }
            });
            for (u, (d, n)) in m {
                by_user.push((
                    u.map_or(i18n::t(i18n::MAC_CYCLES_UNASSIGNED).into(), |u| {
                        l.user_name(u)
                    }),
                    d,
                    n,
                ));
            }
            by_user.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
        }
        let about = Some(self.cycle_note(id)).filter(|a| !a.is_empty());
        // What the last cycles say fits, for a cycle still ahead or running.
        let capacity = (r.status != CycleStatus::Past)
            .then(|| self.cycle_capacity(r.team))
            .flatten()
            .map(|c| {
                let planned = self.cycle_planned(id, c).amount;

                if c.amount <= 0. {
                    return i18n::fill(i18n::t(i18n::MAC_CYCLES_NOTHING_DONE), "planned", planned);
                }
                let text = i18n::t(if c.points {
                    i18n::MAC_CYCLES_CAPACITY_POINTS
                } else {
                    i18n::MAC_CYCLES_CAPACITY_ISSUES
                });
                i18n::fill(
                    &i18n::fill(
                        &i18n::fill(text, "amount", (c.amount * 10.).round() / 10.),
                        "planned",
                        planned,
                    ),
                    "percent",
                    (planned / c.amount * 100.).round() as i64,
                )
            });
        let words =
            |text: String, color| div().text_size(t.text.small).text_color(color).child(text);
        let card = ui::rail_card(cx)
            .p(px(16.))
            .gap(px(14.))
            .children(about.map(|a| words(a, t.colors.text_secondary)))
            .children(capacity.map(|c| words(c, t.colors.text_tertiary)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(progress_ring(
                        "cycle-ring",
                        r.frac(),
                        72.,
                        6.,
                        t.colors.accent,
                        t.colors.border_strong,
                    ))
                    .child(
                        div()
                            .text_size(t.text.heading)
                            .font_weight(FontWeight(600.))
                            .text_color(t.colors.text)
                            .child(format!("{}%", (r.frac() * 100.).round() as i64)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(legend(
                        i18n::t(i18n::MAC_CYCLES_SCOPE),
                        scope,
                        t.colors.text_tertiary,
                        cx,
                    ))
                    .child(legend(
                        i18n::t(i18n::MAC_CYCLES_STARTED),
                        r.started,
                        t.colors.warn,
                        cx,
                    ))
                    .child(legend(
                        i18n::t(i18n::MAC_CYCLES_COMPLETED),
                        r.done,
                        t.colors.accent,
                        cx,
                    )),
            )
            .child(scope_chart(s, 210., 140., cx))
            .child(
                div()
                    .mt(px(4.))
                    .text_size(t.text.small)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text_secondary)
                    .child(i18n::t(i18n::MAC_CYCLES_ASSIGNEES)),
            )
            .children(
                by_user
                    .into_iter()
                    .take(6)
                    .enumerate()
                    .map(|(i, (n, d, tot))| {
                        div()
                            .id(("asg", i))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(t.text.small)
                            .text_color(t.colors.text_secondary)
                            .child(avatar(&n, false, 16.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(n),
                            )
                            .child(progress_bar(
                                "assignee-progress",
                                if tot == 0 { 0. } else { d as f32 / tot as f32 },
                                40.,
                                4.,
                                cx,
                            ))
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(28.))
                                    .whitespace_nowrap()
                                    .text_color(t.colors.text_tertiary)
                                    .child(format!("{d}/{tot}")),
                            )
                    }),
            );
        let panel = div()
            .id("cyc-panel-scroll")
            .w_full()
            .h_full()
            .overflow_y_scroll()
            .px(px(metrics::INSET))
            .pb(px(metrics::INSET))
            .flex()
            .flex_col()
            .child(card)
            .with_scrollbar();
        // The handle lies over the panel, which scrolls under it.
        let panel = div()
            .relative()
            .w(px(self.nav.rail_w))
            .flex_none()
            .h_full()
            .child(panel)
            .child(self.rail_resize_handle(cx));
        div()
            .id("cycle-detail")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .children(filter_bar)
                            .child(issues),
                    )
                    .when(panel_open, |d| d.child(panel)),
            )
            .into_any_element()
    }
    /// Beside the cycle's name in the location bar: its dates and where it stands.
    pub(crate) fn render_cycle_lead(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = theme(cx);
        let Some(r) = self.cycle_rows().into_iter().find(|r| r.id == id) else {
            return vec![];
        };
        vec![
            div()
                .flex_none()
                .ml(px(8.))
                .mr(px(6.))
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(format!("{} - {}", fmt_day(r.starts), fmt_day(r.ends)))
                .into_any_element(),
            self.status_pill(r.status, cx),
        ]
    }

    /// At the right end of the location bar.
    pub(crate) fn render_cycle_actions(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(r) = self.cycle_rows().into_iter().find(|r| r.id == id) else {
            return vec![];
        };
        let mut out = vec![];
        if r.status == CycleStatus::Upcoming {
            out.push(
                ui::bare_text_button(
                    "cyc-start-now",
                    i18n::t(i18n::MAC_CYCLES_START_NOW),
                    None,
                    cx,
                )
                .child(ui::trigger_bounds("cyc-start-now"))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.start_cycle_now(id, cx)),
                )
                .into_any_element(),
            );
        }
        out.push(
            ui::bare_text_button(
                "cyc-add",
                i18n::t(i18n::MAC_CYCLES_ADD_ISSUES),
                Some("plus"),
                cx,
            )
            .child(ui::trigger_bounds("cyc-add"))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_add_to_cycle(id, window, cx)
            }))
            .into_any_element(),
        );
        out.push(
            ui::bare_text_button(
                "cyc-roll",
                i18n::t(i18n::MAC_CYCLES_ROLL_OVER),
                Some("arrow-right"),
                cx,
            )
            .child(ui::trigger_bounds("cyc-roll"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if this.cycle_incomplete(id).is_empty() {
                    this.toasts.push((
                        i18n::t(i18n::MAC_CYCLES_NOTHING_TO_ROLL_OVER).into(),
                        Instant::now(),
                    ));
                } else {
                    this.proj.dlg = Some(Dlg::Rollover(id));
                }
                cx.notify();
            }))
            .into_any_element(),
        );
        out.push(
            ui::bare_button("cyc-edit", "settings", false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_CYCLES_EDIT_CYCLE), None)
                .child(ui::trigger_bounds("cyc-edit"))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_cycle_dialog(Some(id), window, cx)
                }))
                .into_any_element(),
        );
        out
    }
}
