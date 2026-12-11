//! Cycle dialogs: create / edit form and the rollover confirmation.
//! Owns: `render_cycle_dialog`, `render_rollover_dialog`.
//! Depends on: `projects::project_dialog` (shared dialog chrome), `actions` for submit.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Create / edit cycle dialog body.
    pub(crate) fn render_cycle_dialog(
        &mut self,
        id: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let err = self.proj.error.clone();
        let l = self.lookup.clone();
        let sel_team = self.proj.c_team;
        let weeks = self.proj.c_weeks;
        let mut durations = segmented_bar("seg-cycle-length", cx);
        for w in 1..=4 {
            durations = durations.child(
                segment(
                    ("weeks", w as usize),
                    if w == 1 {
                        i18n::t(i18n::MAC_CYCLES_ONE_WEEK).to_string()
                    } else {
                        i18n::fill(i18n::t(i18n::MAC_CYCLES_N_WEEKS), "n", w)
                    },
                    weeks == w,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.proj.c_weeks = w;
                    cx.notify();
                })),
            );
        }
        let mut teams = segmented_bar("seg-cycle-team", cx);
        for (i, tm) in l.teams.iter().enumerate() {
            let tid = tm.id;
            teams = teams.child(
                segment(("cteam", i), tm.name.clone(), tid == sel_team, cx).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        if id.is_none() {
                            this.proj.c_team = tid;
                        }
                        cx.notify();
                    },
                )),
            );
        }
        dialog_card(
            480.,
            if id.is_some() {
                i18n::t(i18n::MAC_CYCLES_EDIT_CYCLE)
            } else {
                i18n::t(i18n::MAC_CYCLES_NEW_CYCLE)
            },
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .when(l.teams.len() > 1, |d| {
                    d.child(self.dlg_label(i18n::t(i18n::MAC_CYCLES_TEAM), cx))
                        .child(teams)
                })
                .child(self.dlg_label(i18n::t(i18n::MAC_CYCLES_NAME_OPTIONAL), cx))
                .child(text_field(
                    "cycle-name",
                    self.proj.focused[0],
                    &self.proj.name,
                    None,
                    None,
                    FieldState::default(),
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_CYCLES_DESCRIPTION_OPTIONAL), cx))
                .child(text_field(
                    "cycle-about",
                    self.proj.focused[1],
                    &self.proj.summary,
                    None,
                    None,
                    FieldState::default(),
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_CYCLES_STARTS), cx))
                .child(text_field(
                    "cycle-start",
                    self.proj.focused[2],
                    &self.proj.start,
                    Some("calendar"),
                    None,
                    FieldState {
                        error: err.is_some(),
                        disabled: false,
                    },
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_CYCLES_DURATION), cx))
                .child(durations)
                .children(err.map(|e| field_error(e, cx)))
                .child(self.dlg_footer(
                    None,
                    if id.is_some() {
                        i18n::t(i18n::MAC_CYCLES_SAVE)
                    } else {
                        i18n::t(i18n::MAC_CYCLES_CREATE_CYCLE)
                    },
                    BtnKind::Primary,
                    false,
                    cx,
                )),
        )
        .into_any_element()
    }

    /// Confirmation dialog for rolling over a cycle.
    pub(crate) fn render_rollover_dialog(
        &mut self,
        from: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let n = self.cycle_incomplete(from).len();
        let name = self
            .lookup
            .cycles
            .iter()
            .find(|c| c.id == from)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let (to_name, created, a, b) = self
            .rollover_target(from)
            .map(|(id, nm, a, b)| (nm, id.is_none(), a, b))
            .unwrap_or_default();
        dialog_card(
            440.,
            i18n::t(i18n::MAC_CYCLES_ROLL_OVER_INCOMPLETE_ISSUES),
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .text_size(t.text.body)
                .text_color(t.colors.text_secondary)
                .child({
                    let key = match (n == 1, created) {
                        (true, false) => i18n::MAC_CYCLES_MOVE_ONE,
                        (false, false) => i18n::MAC_CYCLES_MOVE_MANY,
                        (true, true) => i18n::MAC_CYCLES_MOVE_NEW_ONE,
                        (false, true) => i18n::MAC_CYCLES_MOVE_NEW_MANY,
                    };
                    let text = i18n::fill(i18n::t(key), "n", n);
                    let text = i18n::fill(&text, "from", &name);
                    let text = i18n::fill(&text, "to", &to_name);
                    let text = i18n::fill(&text, "start", fmt_day(a));
                    i18n::fill(&text, "end", fmt_day(b))
                })
                .child(self.dlg_footer(
                    None,
                    i18n::t(i18n::MAC_CYCLES_ROLL_OVER),
                    BtnKind::Primary,
                    n == 0,
                    cx,
                )),
        )
        .into_any_element()
    }
}
