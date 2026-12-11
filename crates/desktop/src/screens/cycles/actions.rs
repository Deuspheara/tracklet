//! Cycle mutations: open dialog, save, rollover incomplete issues.
//! Owns: `open_cycle_dialog`, `save_cycle`, `roll_over_cycle`.
//! All writes go through `Tracklet::mutate`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Fold or unfold one of the Current, Upcoming and Past sections.
    pub(crate) fn toggle_cycle_section(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if !self.proj.collapsed.remove(key) {
            self.proj.collapsed.insert(key);
        }
        cx.notify();
    }

    // ------------------------------------------------------------------ dialogs
    /// Open the create (`None`) or edit dialog for a cycle.
    pub(crate) fn open_cycle_dialog(
        &mut self,
        id: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let l = self.lookup.clone();
        let name: String;
        let start: String;
        self.proj.c_weeks = 2;
        self.proj.c_team = self
            .view
            .team()
            .or_else(|| l.teams.first().map(|t| t.id))
            .unwrap_or_default();
        if let Some(cy) = id.and_then(|i| l.cycles.iter().find(|c| c.id == i)) {
            name = cy.name.clone();
            start = iso_day(cy.starts);
            self.proj.c_team = cy.team;
            self.proj.c_weeks = (((cy.ends - cy.starts + 1) / 7).clamp(1, 4)).max(1);
        } else {
            let last = l
                .cycles
                .iter()
                .filter(|c| c.team == self.proj.c_team)
                .map(|c| c.ends + 1)
                .max()
                .unwrap_or_else(today);
            name = String::new();
            start = iso_day(last.max(today()));
        }
        let inherits = l.team(self.proj.c_team).map_or(0, |t| t.inherits);
        if inherits & model::INHERIT_CYCLES != 0 {
            let why = i18n::t(i18n::MAC_CYCLES_FROM_PARENT);
            self.toasts.push((why.into(), Instant::now()));
            return cx.notify();
        }
        let about = id.map(|i| self.cycle_note(i)).unwrap_or_default();
        self.proj.summary.update(cx, |i, cx| i.set_text(&about, cx));
        self.set_dialog_hints(
            i18n::t(i18n::MAC_CYCLES_CYCLE_NAME),
            i18n::t(i18n::MAC_CYCLES_ADD_ADESCRIPTION),
            cx,
        );
        self.proj.error = None;
        self.proj.cycle_menu = None;
        self.proj.dlg = Some(Dlg::Cycle(id));
        self.proj.name.update(cx, |i, cx| i.set_text(&name, cx));
        self.proj.start.update(cx, |i, cx| i.set_text(&start, cx));
        let inp = self.proj.name.clone();
        inp.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    /// Create or update a cycle from the dialog fields.
    pub(crate) fn save_cycle(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        let Some(start) = parse_day(self.proj.start.read(cx).text()) else {
            self.proj.error = Some(i18n::t(i18n::MAC_CYCLES_START_FORM).into());
            cx.notify();
            return;
        };
        let ends = start + 7 * self.proj.c_weeks - 1;
        let team = self.proj.c_team;
        let l = self.lookup.clone();
        if let Some(o) = l
            .cycles
            .iter()
            .find(|c| c.team == team && Some(c.id) != id && c.starts <= ends && start <= c.ends)
        {
            self.proj.error = Some(i18n::fill(
                &i18n::fill(
                    &i18n::fill(i18n::t(i18n::MAC_CYCLES_OVERLAPS), "name", &o.name),
                    "start",
                    fmt_day(o.starts),
                ),
                "end",
                fmt_day(o.ends),
            ));
            cx.notify();
            return;
        }
        let typed = self.proj.name.read(cx).text().trim().to_string();
        let about = self.proj.summary.read(cx).text().to_string();
        let op = match id {
            Some(cid) => {
                let number = l
                    .cycles
                    .iter()
                    .find(|c| c.id == cid)
                    .map_or(0, |c| c.number);
                let mut f = Fields::new();
                f.insert(
                    "name".into(),
                    Value::Str(if typed.is_empty() {
                        format!("Cycle {number}")
                    } else {
                        typed
                    }),
                );
                f.insert("starts_at".into(), Value::Int(start));
                f.insert("ends_at".into(), Value::Int(ends));
                Op::Update {
                    model: ModelKind::Cycle,
                    id: cid,
                    fields: f,
                }
            }
            None => {
                let number = l
                    .cycles
                    .iter()
                    .filter(|c| c.team == team)
                    .map(|c| c.number)
                    .max()
                    .unwrap_or(0)
                    + 1;
                let nid = self.sync.with_core(|c| c.new_id());
                Op::Insert {
                    model: ModelKind::Cycle,
                    id: nid,
                    fields: Cycle {
                        id: nid,
                        team_id: team,
                        number,
                        name: if typed.is_empty() {
                            format!("Cycle {number}")
                        } else {
                            typed
                        },
                        starts_at: start,
                        ends_at: ends,
                    }
                    .to_fields(),
                }
            }
        };
        let cycle = match &op {
            Op::Insert { id, .. } | Op::Update { id, .. } => *id,
            _ => return,
        };
        let mut ops = vec![op];
        ops.extend(self.note_cycle_op(cycle, team, &about));
        self.mutate(ops, cx);
        self.proj.dlg = None;
        self.toasts.push((
            if id.is_some() {
                i18n::t(i18n::MAC_CYCLES_CYCLE_SAVED).into()
            } else {
                i18n::t(i18n::MAC_CYCLES_CYCLE_CREATED).to_string()
            },
            Instant::now(),
        ));
        cx.notify();
    }

    /// Move the incomplete issues of a cycle into the next one.
    pub(crate) fn roll_over_cycle(&mut self, from: Uuid, cx: &mut Context<Self>) {
        let ids = self.cycle_incomplete(from);
        let Some((target, name, a, b)) = self.rollover_target(from) else {
            return;
        };
        let team = self
            .lookup
            .cycles
            .iter()
            .find(|c| c.id == from)
            .map(|c| (c.team, c.number));
        let mut ops = vec![];
        let to = match target {
            Some(t) => t,
            None => {
                let (team, number) = team.unwrap_or_default();
                let nid = super::automation::cycle_id(team, number + 1);
                ops.push(Op::Insert {
                    model: ModelKind::Cycle,
                    id: nid,
                    fields: Cycle {
                        id: nid,
                        team_id: team,
                        number: number + 1,
                        name: name.clone(),
                        starts_at: a,
                        ends_at: b,
                    }
                    .to_fields(),
                });
                nid
            }
        };
        for id in &ids {
            let mut f = Fields::new();
            f.insert("cycle_id".into(), Value::Id(to));
            ops.push(Op::Update {
                model: ModelKind::Issue,
                id: *id,
                fields: f,
            });
        }
        self.mutate(ops, cx);
        self.proj.dlg = None;
        self.toasts.push((
            i18n::fill(
                &i18n::fill(
                    i18n::t(if ids.len() == 1 {
                        i18n::MAC_CYCLES_ROLLED_ONE
                    } else {
                        i18n::MAC_CYCLES_ROLLED_MANY
                    }),
                    "n",
                    ids.len(),
                ),
                "name",
                &name,
            ),
            Instant::now(),
        ));
        cx.notify();
    }
}
