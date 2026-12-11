//! Cycle scope chart: series computation and the chart card.
//! Owns: `cycle_series`, `series_for`, `render_cycle_chart`.
//! Depends on: `ui::ChartSeries` chart component.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Daily scope / started / completed series. Scope comes from issue creation days; the model
    /// has no completion timestamps, so completions are placed from `IssueHistory` state changes
    /// when loaded and otherwise spread evenly over the elapsed days (documented approximation).
    pub(crate) fn cycle_series(&self, cy: &CRow) -> ChartSeries {
        self.series_core(&cy.issues, cy.starts, cy.ends, Some(cy.id))
    }

    /// Scope / completion chart series for a set of issues over a date range.
    pub(crate) fn series_for(&self, ids: &[Uuid], starts: i64, ends: i64) -> ChartSeries {
        self.series_core(ids, starts, ends, None)
    }

    /// Shared series computation. With `cycle`, an issue enters the scope on the day the history
    /// says it joined that cycle (`cycle_id` change), so mid-cycle additions step the scope line.
    fn series_core(
        &self,
        ids: &[Uuid],
        starts: i64,
        ends: i64,
        cycle: Option<Uuid>,
    ) -> ChartSeries {
        let td = today();
        let days = (ends - starts + 1).max(2) as usize;
        let today_i = ((td - starts).clamp(0, days as i64 - 1)) as usize;
        let l = &self.lookup;
        let issues: std::collections::HashSet<Uuid> = ids.iter().copied().collect();
        let (created, done_days, started_n) = self.sync.read(|c| {
            // (issue, cycle) -> day the issue joined the cycle, from `cycle_id` history entries.
            let mut joined: HashMap<(Uuid, Uuid), i64> = HashMap::new();
            if cycle.is_some() {
                for h in c.pool.all(ModelKind::IssueHistory) {
                    if h.str("field") != "cycle_id" {
                        continue;
                    }
                    let (Some(iid), Some(to)) = (
                        h.id_field("issue_id"),
                        h.get("to_value")
                            .and_then(Value::as_str)
                            .and_then(|s| Uuid::parse_str(s).ok()),
                    ) else {
                        continue;
                    };
                    let day = h.int("created_at") / 86_400_000;
                    let e = joined.entry((iid, to)).or_insert(day);
                    *e = (*e).max(day);
                }
            }
            let mut created: Vec<i64> = vec![];
            let mut done_ids: Vec<Uuid> = vec![];
            let mut started_n = 0usize;
            for id in &issues {
                let Some(r) = c.pool.get(ModelKind::Issue, *id) else {
                    continue;
                };
                if !matches!(r.get("archived_at"), Some(Value::Null)) {
                    continue;
                }
                let kind = r
                    .id_field("state_id")
                    .and_then(|s| l.states.get(&s))
                    .map_or(1, |s| s.kind);
                if kind == STATE_CANCELED {
                    continue;
                }
                created.push(r.int("created_at") / 86_400_000);
                if let Some(day) = cycle.and_then(|cy| joined.get(&(*id, cy)).copied()) {
                    *created.last_mut().unwrap() = day;
                }
                if kind == STATE_DONE {
                    done_ids.push(*id);
                } else if kind == STATE_STARTED {
                    started_n += 1;
                }
            }
            let mut hist: HashMap<Uuid, i64> = HashMap::new();
            for h in c.pool.all(ModelKind::IssueHistory) {
                if h.str("field") != "state_id" {
                    continue;
                }
                let Some(iid) = h.id_field("issue_id") else {
                    continue;
                };
                let to_done = h
                    .get("to_value")
                    .and_then(|v| match v {
                        Value::Str(s) => Uuid::parse_str(s).ok(),
                        _ => None,
                    })
                    .and_then(|s| l.states.get(&s))
                    .is_some_and(|s| s.kind == STATE_DONE);
                if to_done && done_ids.contains(&iid) {
                    hist.insert(iid, h.int("created_at") / 86_400_000);
                }
            }
            let unknown = done_ids.iter().filter(|i| !hist.contains_key(i)).count();
            let mut done_days: Vec<i64> = hist.values().copied().collect();
            for k in 0..unknown {
                done_days.push(starts + ((k as i64 + 1) * today_i as i64) / (unknown as i64 + 1));
            }
            (created, done_days, started_n)
        });
        let mut s = ChartSeries {
            today: today_i,
            ..Default::default()
        };
        for i in 0..days {
            let d = starts + i as i64;
            s.scope
                .push(created.iter().filter(|c| **c <= d).count() as f32);
            let done = done_days.iter().filter(|c| **c <= d).count() as f32;
            s.completed.push(done);
            let ramp = if today_i == 0 {
                1.
            } else {
                (i as f32 / today_i as f32).min(1.)
            };
            s.started.push(done + started_n as f32 * ramp);
        }
        // Issues created before the cycle began count from day one.
        s
    }

    /// Stats strip and scope chart under the current cycle.
    pub(super) fn render_cycle_chart(&mut self, r: &CRow, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let s = self.cycle_series(r);
        let scope = s.scope.last().copied().unwrap_or(0.) as usize;
        div()
            .flex_none()
            .px(px(24.))
            .py(px(14.))
            .flex()
            .gap(px(24.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .child(
                div()
                    .w(px(176.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(progress_ring(
                                "chart-ring",
                                r.frac(),
                                56.,
                                5.,
                                t.colors.accent,
                                t.colors.border_strong,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(t.text.heading)
                                            .font_weight(FontWeight(600.))
                                            .text_color(t.colors.text)
                                            .child(format!(
                                                "{}%",
                                                (r.frac() * 100.).round() as i64
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(t.text.small)
                                            .text_color(t.colors.text_tertiary)
                                            .child(i18n::t(i18n::MAC_CYCLES_COMPLETE)),
                                    ),
                            ),
                    )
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
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(scope_chart(s, 640., 120., cx)),
            )
            .into_any_element()
    }
}
