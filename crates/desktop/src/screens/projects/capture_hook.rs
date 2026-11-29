//! `--route` capture hook for the projects / cycles screens (offscreen harness only).
//! Owns: `proj_capture`.
//! Depends on: `harness::capture::routes` calls it first.
use super::*;

impl Tracklet {
    /// Demo milestones and updates for the capture states (written through the normal mutation path).
    fn seed_wave_d_demo(&mut self, project: Uuid, cx: &mut Context<Self>) {
        let td = today();
        let keys = model::fracindex::spread(3);
        let ids: Vec<Uuid> = (0..3)
            .map(|_| self.sync.with_core(|c| c.new_id()))
            .collect();
        let mut ops: Vec<Op> = vec![];
        for (i, (name, desc, days)) in [
            ("Alpha", "Internal dogfooding", -4i64),
            ("Beta", "Invite 50 customers", 18),
            ("General availability", "Public launch", 52),
        ]
        .into_iter()
        .enumerate()
        {
            ops.push(Op::Insert {
                model: ModelKind::Milestone,
                id: ids[i],
                fields: model::Milestone {
                    id: ids[i],
                    project_id: project,
                    name: name.into(),
                    description: Some(desc.into()),
                    target_date: Some(td + days),
                    sort_key: keys[i].clone(),
                    completed_at: (i == 0).then(display_now_ms),
                }
                .to_fields(),
            });
        }
        self.mutate(ops, cx);
        for (n, iid) in self.project_issue_ids(project).into_iter().enumerate() {
            self.set_issue_milestone(iid, Some(ids[n % 3]), cx);
        }
        let me = self.me;
        let others: Vec<Uuid> = self
            .lookup
            .users
            .keys()
            .copied()
            .filter(|u| *u != me)
            .collect();
        let mut upd = vec![];
        for (i, (health, body, hours)) in [
            (1i64, "Beta slipped two days: the sync backfill needs another pass. Everything else is on track.", 6i64),
            (0, "Alpha shipped to the team. Feedback is mostly about onboarding copy.", 24 * 9),
        ]
        .into_iter()
        .enumerate()
        {
            let id = self.sync.with_core(|c| c.new_id());
            upd.push(Op::Insert {
                model: ModelKind::ProjectUpdate,
                id,
                fields: model::ProjectUpdate {
                    id,
                    project_id: project,
                    author_id: if i == 0 { me } else { others.first().copied().unwrap_or(me) },
                    health,
                    body: body.into(),
                    created_at: display_now_ms() - hours * 3_600_000,
                }
                .to_fields(),
            });
        }
        self.mutate(upd, cx);
        for u in others.iter().take(2) {
            self.toggle_project_member(project, *u, cx);
        }
        if let Some(t) = self.lookup.teams.first().map(|t| t.id) {
            self.toggle_project_team(project, t, cx);
        }
    }

    /// `--route` handling for the projects / cycles screens (`capture.rs` calls this first).
    /// Returns `None` when the route is not ours, else whether the filter chips of the
    /// `list-dark-project-issues` reference should be applied (done by the caller).
    pub(crate) fn proj_capture(
        &mut self,
        route: &str,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let st = state.unwrap_or("");
        let current_cycle = || {
            let td = today();
            self.lookup
                .cycles
                .iter()
                .find(|c| c.starts <= td && td <= c.ends)
                .or(self.lookup.cycles.first())
                .map(|c| c.id)
        };
        let cyc = current_cycle();
        let pulse = self
            .lookup
            .projects
            .iter()
            .find(|p| p.name == "Tidal")
            .or(self.lookup.projects.first())
            .map(|p| p.id);
        let mut chips = false;
        match route {
            "projects" | "project-create" => {
                self.set_view(View::Projects, window, cx);
                if let Some(z) = st.strip_prefix("timeline-") {
                    self.proj.mode = ProjMode::Timeline;
                    self.proj.zoom = match z {
                        "month" => Zoom::Month,
                        "week" => Zoom::Week,
                        "quarter" => Zoom::Quarter,
                        _ => Zoom::Year,
                    };
                    if z == "menu" {
                        self.proj.zoom = Zoom::Year;
                        self.proj.menu = Some(ProjMenu::Zoom);
                    }
                }
                if st.starts_with("plans") {
                    self.seed_plan_demo(cx);
                }
                match st {
                    "filter-menu" | "plans-filter" => self.proj.menu = Some(ProjMenu::Filter),
                    "display-menu" | "plans-display" => self.proj.menu = Some(ProjMenu::Display),
                    "plans-timeline" => {
                        self.proj.mode = ProjMode::Timeline;
                        self.proj.zoom = Zoom::Quarter;
                    }
                    "plans-priority" => self.proj.group_by = ProjGroup::Priority,
                    "plans-label" => self.proj.group_by = ProjGroup::Label,
                    _ => {}
                }
                if route == "project-create" {
                    self.open_project_dialog(None, window, cx);
                }
            }
            "project-detail" | "project-edit" => {
                let id = match st {
                    "plans" | "blocked-by" | "priority" => self.seed_plan_demo(cx)?,
                    _ => pulse?,
                };
                self.open_project(id, window, cx);
                if matches!(st, "milestones" | "updates" | "people") {
                    self.seed_wave_d_demo(id, cx);
                }
                match st {
                    "people" => self.proj.pd_menu = Some(PdMenu::Members),
                    "blocked-by" => self.proj.pd_menu = Some(PdMenu::BlockedBy),
                    "priority" => self.proj.pd_menu = Some(PdMenu::Priority),
                    "issues" | "issues-filtered" => {
                        self.proj.tab = DetailTab::Issues;
                        chips = st == "issues-filtered";
                    }
                    "milestones" => self.proj.tab = DetailTab::Milestones,
                    _ => {}
                }
                if route == "project-edit" {
                    self.open_project_dialog(Some(id), window, cx);
                }
            }
            "cycles" | "cycle-create" | "rollover" => {
                self.set_view(View::Cycles, window, cx);
                match (route, st) {
                    ("cycle-create", _) => self.open_cycle_dialog(None, window, cx),
                    ("rollover", _) => self.proj.dlg = cyc.map(Dlg::Rollover),
                    (_, "menu") => self.proj.cycle_menu = cyc,
                    _ => {}
                }
            }
            "cycle-detail" => {
                self.set_view(View::Cycle(cyc?), window, cx);
                match st {
                    "upcoming" => {
                        let td = today();
                        let next = self.lookup.cycles.iter().find(|c| c.starts > td)?.id;
                        self.set_view(View::Cycle(next), window, cx);
                    }
                    "add-issues" => self.open_add_to_cycle(cyc?, window, cx),
                    "automation" => {
                        let team = self.lookup.teams.first().map(|t| t.id)?;
                        self.open_cycle_rule_dialog(team, cx);
                    }
                    _ => {}
                }
            }
            "save-view" => {
                let team = self.lookup.teams.first().map(|t| t.id)?;
                self.set_view(View::Team(team), window, cx);
                self.apply_filter(|f, _| f.priority = Some(1), cx);
                self.open_save_view_dialog(None, cx);
            }
            "saved-view" => {
                let team = self.lookup.teams.first().map(|t| t.id)?;
                self.set_view(View::Team(team), window, cx);
                self.apply_filter(|f, _| f.priority = Some(1), cx);
                let name = if st == "crowded" {
                    "Urgent issues that block the offline-first release, triaged every Monday morning"
                } else {
                    "Urgent issues"
                };
                self.save_view_as(name.into(), ViewScope::Workspace, cx);
                self.filter = Filter::default();
                let id = self.lookup.views.first().map(|v| v.0)?;
                self.set_view(View::Saved(id), window, cx);
                if st == "unsaved" {
                    self.apply_filter(|f, _| f.unassigned = true, cx);
                }
            }
            _ => return None,
        }
        cx.notify();
        Some(chips)
    }
}
