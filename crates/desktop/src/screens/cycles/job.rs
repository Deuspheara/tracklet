//! Cycle automation job: snapshot -> `automation::plan` -> writes, plus the per-team rule dialog.
//! Owns: `cycle_rules`, `run_cycle_job`, `maybe_run_cycle_job`, `open_cycle_rule_dialog`,
//! `save_cycle_rule`, `render_cycle_rule_dialog`.
//! The job runs once per day on the first online client whose role is admin or owner; because the
//! plan only depends on the shared state and uses deterministic ids it is safe if several clients race.
use super::automation::{self, Cyc, Rule};
use super::*;
use crate::i18n;
use model::{CycleRule, INHERIT_CYCLES, cycle_rule_id};

impl Tracklet {
    /// Automation rules stored in the workspace (teams without a row have none).
    pub(crate) fn cycle_rules(&self) -> Vec<Rule> {
        self.sync.read(|c| {
            let mut v: Vec<Rule> = c
                .pool
                .all(ModelKind::CycleRule)
                .filter_map(|r| {
                    Some(Rule {
                        team: r.id_field("team_id")?,
                        cadence_weeks: r.int("cadence_weeks"),
                        auto_start: matches!(r.get("auto_start"), Some(Value::Bool(true))),
                        cooldown_days: r.int("cooldown_days"),
                        rollover: matches!(r.get("rollover"), Some(Value::Bool(true))),
                    })
                })
                .collect();
            v.sort_by_key(|r| r.team);
            v
        })
    }

    /// Plan the automation for today from the current pool.
    fn cycle_job_plan(&self, manual: bool) -> automation::Plan {
        let l = &self.lookup;
        let cycles: Vec<Cyc> = l
            .cycles
            .iter()
            .map(|c| Cyc {
                id: c.id,
                team: c.team,
                number: c.number,
                starts: c.starts,
                ends: c.ends,
            })
            .collect();
        let open: Vec<(Uuid, Uuid)> = self.sync.read(|c| {
            cycles
                .iter()
                .flat_map(|cy| {
                    c.pool
                        .by_index(ModelKind::Issue, "cycle_id", cy.id)
                        .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
                        .filter(|r| {
                            r.id_field("state_id")
                                .and_then(|s| l.states.get(&s))
                                .is_none_or(|s| s.kind < STATE_DONE)
                        })
                        .map(|r| (r.id, cy.id))
                        .collect::<Vec<_>>()
                })
                .collect()
        });
        let mut rules = self.cycle_rules();
        if manual {
            // A manual run still rolls over for teams that never configured automation.
            for t in &l.teams {
                if !rules.iter().any(|r| r.team == t.id) {
                    rules.push(Rule {
                        team: t.id,
                        cadence_weeks: 2,
                        auto_start: false,
                        cooldown_days: 0,
                        rollover: true,
                    });
                }
            }
        }
        // A sub-team that inherits cycles makes none: the server copies its parent's. Its
        // unfinished issues roll over as the parent's do.
        for t in l.teams.iter().filter(|t| t.inherits & INHERIT_CYCLES != 0) {
            let parents = rules.iter().find(|r| Some(r.team) == t.parent).copied();
            rules.retain(|r| r.team != t.id);
            if let Some(rule) = parents {
                rules.push(Rule {
                    team: t.id,
                    auto_start: false,
                    ..rule
                });
            }
        }
        automation::plan(today(), &rules, &cycles, &open)
    }

    /// Run the automation now. `manual` also covers teams without a rule (rollover only) and
    /// reports "up to date" in a toast. Returns the number of writes.
    pub(crate) fn run_cycle_job(&mut self, manual: bool, cx: &mut Context<Self>) -> usize {
        let plan = self.cycle_job_plan(manual);
        if plan.is_empty() {
            if manual {
                self.toasts.push((
                    i18n::t(i18n::MAC_CYCLES_CYCLES_ARE_UP_TO_DATE).into(),
                    Instant::now(),
                ));
                cx.notify();
            }
            return 0;
        }
        let writes = plan.new_cycles.len() + plan.moves.len();
        if !plan.new_cycles.is_empty() {
            let ops = plan
                .new_cycles
                .iter()
                .map(|c| Op::Insert {
                    model: ModelKind::Cycle,
                    id: c.id,
                    fields: Cycle {
                        id: c.id,
                        team_id: c.team,
                        number: c.number,
                        name: format!("Cycle {}", c.number),
                        starts_at: c.starts,
                        ends_at: c.ends,
                    }
                    .to_fields(),
                })
                .collect();
            self.mutate(ops, cx);
        }
        for chunk in plan.moves.chunks(MAX_OPS_PER_TX) {
            let ops = chunk
                .iter()
                .map(|(issue, to)| {
                    let mut f = Fields::new();
                    f.insert("cycle_id".into(), Value::Id(*to));
                    Op::Update {
                        model: ModelKind::Issue,
                        id: *issue,
                        fields: f,
                    }
                })
                .collect();
            self.mutate(ops, cx);
        }
        self.toasts.push((
            i18n::fill(
                &i18n::fill(
                    i18n::t(if plan.moves.len() == 1 {
                        i18n::MAC_CYCLES_JOB_DONE_ONE
                    } else {
                        i18n::MAC_CYCLES_JOB_DONE_MANY
                    }),
                    "created",
                    plan.new_cycles.len(),
                ),
                "n",
                plan.moves.len(),
            ),
            Instant::now(),
        ));
        cx.notify();
        writes
    }

    /// Daily guard: admin/owner, live connection, at most once per calendar day.
    pub(crate) fn maybe_run_cycle_job(&mut self, cx: &mut Context<Self>) {
        let td = today();
        if self.proj.cycle_job_day == Some(td) || self.settings_my_role() < ROLE_ADMIN {
            return;
        }
        let live = self.sync.with_core(|c| c.conn == sync_client::Conn::Live);
        if !live || self.cycle_rules().is_empty() {
            return;
        }
        self.proj.cycle_job_day = Some(td);
        self.run_cycle_job(false, cx);
    }

    /// Open the automation dialog of a team, prefilled from its rule.
    pub(crate) fn open_cycle_rule_dialog(&mut self, team: Uuid, cx: &mut Context<Self>) {
        let r = self
            .cycle_rules()
            .into_iter()
            .find(|r| r.team == team)
            .unwrap_or(Rule {
                team,
                cadence_weeks: 2,
                auto_start: true,
                cooldown_days: 0,
                rollover: true,
            });
        self.proj.c_weeks = r.cadence_weeks.clamp(1, 4);
        self.proj.r_auto = r.auto_start;
        self.proj.r_cooldown = r.cooldown_days;
        self.proj.r_rollover = r.rollover;
        self.proj.error = None;
        self.proj.cycle_menu = None;
        self.proj.dlg = Some(Dlg::CycleRule(team));
        cx.notify();
    }

    /// Persist the rule (deterministic id: insert once, then update).
    pub(crate) fn save_cycle_rule(&mut self, team: Uuid, cx: &mut Context<Self>) {
        let id = cycle_rule_id(team);
        let exists = self
            .sync
            .read(|c| c.pool.get(ModelKind::CycleRule, id).is_some());
        let rule = CycleRule {
            id,
            team_id: team,
            cadence_weeks: self.proj.c_weeks,
            auto_start: self.proj.r_auto,
            cooldown_days: self.proj.r_cooldown,
            rollover: self.proj.r_rollover,
        };
        let op = if exists {
            let mut f = rule.to_fields();
            f.remove("id");
            f.remove("team_id");
            Op::Update {
                model: ModelKind::CycleRule,
                id,
                fields: f,
            }
        } else {
            Op::Insert {
                model: ModelKind::CycleRule,
                id,
                fields: rule.to_fields(),
            }
        };
        self.mutate(vec![op], cx);
        self.proj.dlg = None;
        self.proj.cycle_job_day = None;
        self.toasts.push((
            i18n::t(i18n::MAC_CYCLES_AUTOMATION_SAVED).into(),
            Instant::now(),
        ));
        cx.notify();
    }

    pub(crate) fn render_cycle_rule_dialog(
        &mut self,
        team: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let name = self
            .lookup
            .team(team)
            .map_or(String::new(), |t| t.name.clone());
        let weeks = self.proj.c_weeks;
        let mut cadence = segmented_bar("seg-cadence", cx);
        for w in 1..=4 {
            cadence = cadence.child(
                segment(
                    ("rule-weeks", w as usize),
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
        let mut cooldown = segmented_bar("seg-cooldown", cx);
        for d in [0i64, 1, 2, 7] {
            cooldown = cooldown.child(
                segment(
                    ("rule-cd", d as usize),
                    if d == 0 {
                        i18n::t(i18n::MAC_CYCLES_NONE).to_string()
                    } else {
                        if d == 1 {
                            i18n::t(i18n::MAC_CYCLES_ONE_DAY).to_string()
                        } else {
                            i18n::fill(i18n::t(i18n::MAC_CYCLES_N_DAYS), "n", d)
                        }
                    },
                    self.proj.r_cooldown == d,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.proj.r_cooldown = d;
                    cx.notify();
                })),
            );
        }
        let row = |key: &'static str,
                   label: &'static str,
                   hint: &'static str,
                   on: bool,
                   cx: &mut Context<Self>,
                   f: fn(&mut Self)| {
            div()
                .mt(px(14.))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(t.text.body)
                                .text_color(t.colors.text)
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(t.text.small)
                                .text_color(t.colors.text_tertiary)
                                .child(hint),
                        ),
                )
                .child(
                    toggle(key, on, false, cx)
                        .accessibility_label(label)
                        .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                            f(this);
                            cx.notify();
                        })),
                )
        };
        dialog_card(
            480.,
            i18n::fill(i18n::t(i18n::MAC_CYCLES_AUTOMATION_NAMED), "name", &name),
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .child(self.dlg_label(i18n::t(i18n::MAC_CYCLES_CADENCE), cx))
                .child(cadence)
                .child(self.dlg_label(i18n::t(i18n::MAC_CYCLES_COOLDOWN_BETWEEN_CYCLES), cx))
                .child(cooldown)
                .child(row(
                    "rule-auto",
                    i18n::t(i18n::MAC_CYCLES_CREATE_NEXT),
                    i18n::t(i18n::MAC_CYCLES_KEEPS_TWO),
                    self.proj.r_auto,
                    cx,
                    |this| this.proj.r_auto = !this.proj.r_auto,
                ))
                .child(row(
                    "rule-rollover",
                    i18n::t(i18n::MAC_CYCLES_ROLL_UNFINISHED),
                    i18n::t(i18n::MAC_CYCLES_WHEN_ENDS),
                    self.proj.r_rollover,
                    cx,
                    |this| this.proj.r_rollover = !this.proj.r_rollover,
                ))
                .child(
                    self.dlg_footer(
                        Some(
                            button(
                                "rule-run",
                                i18n::t(i18n::MAC_CYCLES_RUN_NOW),
                                BtnKind::Ghost,
                                false,
                                cx,
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.save_cycle_rule(team, cx);
                                this.run_cycle_job(true, cx);
                            }))
                            .into_any_element(),
                        ),
                        i18n::t(i18n::MAC_CYCLES_SAVE),
                        BtnKind::Primary,
                        false,
                        cx,
                    ),
                ),
        )
        .into_any_element()
    }
}
