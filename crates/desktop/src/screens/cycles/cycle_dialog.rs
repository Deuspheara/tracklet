//! Cycle dialogs: create / edit form and the rollover confirmation.
//! Owns: `render_cycle_dialog`, `render_rollover_dialog`.
//! Depends on: `projects::project_dialog` (shared dialog chrome), `actions` for submit.
use super::*;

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
                    format!("{w} week{}", if w == 1 { "" } else { "s" }),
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
                "Edit cycle"
            } else {
                "New cycle"
            },
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .when(l.teams.len() > 1, |d| {
                    d.child(self.dlg_label("Team", cx)).child(teams)
                })
                .child(self.dlg_label("Name (optional)", cx))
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
                .child(self.dlg_label("Description (optional)", cx))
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
                .child(self.dlg_label("Starts", cx))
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
                .child(self.dlg_label("Duration", cx))
                .child(durations)
                .children(err.map(|e| field_error(e, cx)))
                .child(self.dlg_footer(
                    None,
                    if id.is_some() { "Save" } else { "Create cycle" },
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
            "Roll over incomplete issues",
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .text_size(t.text.body)
                .text_color(t.colors.text_secondary)
                .child(format!(
                    "Move {n} incomplete issue{} from {name} to {to_name} ({} - {}){}.",
                    if n == 1 { "" } else { "s" },
                    fmt_day(a),
                    fmt_day(b),
                    if created {
                        ", which will be created"
                    } else {
                        ""
                    }
                ))
                .child(self.dlg_footer(None, "Roll over", BtnKind::Primary, n == 0, cx)),
        )
        .into_any_element()
    }
}
