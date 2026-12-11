//! "Add issues to cycle" multi-picker: search the team's open issues, tick several, add them at once.
//! Owns: `open_add_to_cycle`, `add_cycle_candidates`, `add_selected_to_cycle`, `render_add_to_cycle_dialog`.
//! Reuses the shared dialog chrome and the `proj.summary` input as the search box.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Open the picker for a cycle with nothing ticked.
    pub(crate) fn open_add_to_cycle(
        &mut self,
        cycle: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.proj.add_sel.clear();
        self.set_dialog_hints("", i18n::t(i18n::MAC_CYCLES_SEARCH_ISSUES), cx);
        self.proj.error = None;
        self.proj.dlg = Some(Dlg::AddToCycle(cycle));
        self.proj.summary.update(cx, |i, cx| i.set_text("", cx));
        let inp = self.proj.summary.clone();
        inp.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    /// `(id, identifier, title)` of open issues of the cycle's team that are not in the cycle yet and
    /// match `query` (identifier or title), best first, at most `limit`.
    pub(crate) fn add_cycle_candidates(
        &self,
        cycle: Uuid,
        query: &str,
        limit: usize,
    ) -> Vec<(Uuid, String, String)> {
        let l = &self.lookup;
        let Some(team) = l.cycles.iter().find(|c| c.id == cycle).map(|c| c.team) else {
            return vec![];
        };
        let q = query.trim().to_lowercase();
        let mut v: Vec<(i64, Uuid, String, String)> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Issue, "team_id", team)
                .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
                .filter(|r| r.id_field("cycle_id") != Some(cycle))
                .filter(|r| {
                    r.id_field("state_id")
                        .and_then(|s| l.states.get(&s))
                        .is_none_or(|s| s.kind < STATE_DONE)
                })
                .filter_map(|r| {
                    let ident = l.identifier(r);
                    let title = r.str("title").to_string();
                    let hay = format!("{} {}", ident.to_lowercase(), title.to_lowercase());
                    (q.is_empty() || hay.contains(&q))
                        .then(|| (r.int("created_at"), r.id, ident, title))
                })
                .collect()
        });
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        v.truncate(limit);
        v.into_iter().map(|(_, id, a, b)| (id, a, b)).collect()
    }

    /// Move the ticked issues into the cycle (one transaction) and close the picker.
    pub(crate) fn add_selected_to_cycle(&mut self, cycle: Uuid, cx: &mut Context<Self>) {
        let ids: Vec<Uuid> = std::mem::take(&mut self.proj.add_sel).into_iter().collect();
        if ids.is_empty() {
            return;
        }
        self.set_field(&ids, "cycle_id", Value::Id(cycle), cx);
        self.proj.dlg = None;
        self.toasts.push((
            i18n::fill(
                i18n::t(if ids.len() == 1 {
                    i18n::MAC_CYCLES_ADDED_ONE
                } else {
                    i18n::MAC_CYCLES_ADDED_MANY
                }),
                "n",
                ids.len(),
            ),
            Instant::now(),
        ));
        cx.notify();
    }

    pub(crate) fn render_add_to_cycle_dialog(
        &mut self,
        cycle: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let query = self.proj.summary.read(cx).text().to_string();
        let rows = self.add_cycle_candidates(cycle, &query, 40);
        let n = self.proj.add_sel.len();
        let list: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(i, (id, ident, title))| {
                let on = self.proj.add_sel.contains(&id);
                div()
                    .id(("add-cyc", i))
                    .pressable_toggled(format!("{ident} {title}"), on)
                    .h(px(32.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(t.radii.md)
                    .cursor_pointer()
                    .text_size(t.text.body)
                    .hover_bg(t.colors.popover_hover, t.radii.md)
                    .child(picker_checkbox(on, cx))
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
                            .text_color(t.colors.text)
                            .child(title),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if !this.proj.add_sel.remove(&id) {
                            this.proj.add_sel.insert(id);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let empty = list.is_empty();
        dialog_card(
            560.,
            i18n::t(i18n::MAC_CYCLES_ADD_ISSUES_TO_CYCLE),
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .child(text_field(
                    "add-cyc-search",
                    self.proj.focused[1],
                    &self.proj.summary,
                    Some("search"),
                    None,
                    FieldState::default(),
                    None,
                    cx,
                ))
                .child(
                    div()
                        .id("add-cyc-list")
                        .mt(px(10.))
                        .h(px(280.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(list)
                        .when(empty, |d| {
                            d.items_center().justify_center().child(
                                div()
                                    .text_size(t.text.small)
                                    .text_color(t.colors.text_tertiary)
                                    .child(i18n::t(i18n::MAC_CYCLES_NO_OPEN_ISSUES_TO_ADD)),
                            )
                        })
                        .with_scrollbar(),
                )
                .child(
                    div()
                        .mt(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(t.text.small)
                                .text_color(t.colors.text_tertiary)
                                .child(i18n::fill(i18n::t(i18n::MAC_CYCLES_N_SELECTED), "n", n)),
                        )
                        .child(div().flex_1())
                        .child(
                            button(
                                "add-cyc-cancel",
                                i18n::t(i18n::MAC_CYCLES_CANCEL),
                                BtnKind::Secondary,
                                false,
                                cx,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| this.close_project_dialog(cx),
                            )),
                        )
                        .child(
                            button(
                                "add-cyc-ok",
                                if n == 0 {
                                    i18n::t(i18n::MAC_CYCLES_ADD).to_string()
                                } else {
                                    i18n::fill(i18n::t(i18n::MAC_CYCLES_ADD_N), "n", n)
                                },
                                BtnKind::Primary,
                                n == 0,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.add_selected_to_cycle(cycle, cx)
                                },
                            )),
                        ),
                ),
        )
        .into_any_element()
    }
}
