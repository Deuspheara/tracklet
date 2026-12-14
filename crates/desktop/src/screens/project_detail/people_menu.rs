//! Inline status / lead / members / teams / initiative menus of the project overview and their
//! mutations.
//! Owns: `project_members`, `project_teams`, `set_project_state`, `set_project_lead`,
//! `toggle_project_member`, `toggle_project_team`, `restore_project`, `render_pd_menu`.
//! Members and teams are `ProjectMember` / `ProjectTeam` rows (one per pair, deterministic ids so a
//! second client toggling the same pair converges).
use super::projects::{PSTATE_ORDER, PdMenu, pstatus};
use super::*;
use crate::i18n;
use gpui::App;
use model::Entity as _;
use model::{ProjectMember, ProjectTeam};
use protocol::Op;

/// Deterministic id of a (project, other) pair row.
fn pair_id(kind: &str, project: Uuid, other: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("{kind}:{project}:{other}").as_bytes())
}

impl Tracklet {
    /// Users that are members of the project.
    pub(crate) fn project_members(&self, project: Uuid) -> Vec<Uuid> {
        self.sync.read(|c| {
            let mut v: Vec<Uuid> = c
                .pool
                .by_index(ModelKind::ProjectMember, "project_id", project)
                .filter_map(|r| r.id_field("user_id"))
                .collect();
            v.sort();
            v
        })
    }

    /// Teams the project belongs to.
    pub(crate) fn project_teams(&self, project: Uuid) -> Vec<Uuid> {
        self.sync.read(|c| {
            let mut v: Vec<Uuid> = c
                .pool
                .by_index(ModelKind::ProjectTeam, "project_id", project)
                .filter_map(|r| r.id_field("team_id"))
                .collect();
            v.sort();
            v
        })
    }

    /// Change the project status (the `state` field).
    pub(crate) fn set_project_state(&mut self, project: Uuid, state: i64, cx: &mut Context<Self>) {
        let mut f = Fields::new();
        f.insert("state".into(), Value::Int(state));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Project,
                id: project,
                fields: f,
            }],
            cx,
        );
        self.proj.pd_menu = None;
        cx.notify();
    }

    pub(crate) fn set_project_lead(
        &mut self,
        project: Uuid,
        lead: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let mut f = Fields::new();
        f.insert("lead_id".into(), lead.map_or(Value::Null, Value::Id));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Project,
                id: project,
                fields: f,
            }],
            cx,
        );
        self.proj.pd_menu = None;
        cx.notify();
    }

    /// Add or remove a member.
    pub(crate) fn toggle_project_member(
        &mut self,
        project: Uuid,
        user: Uuid,
        cx: &mut Context<Self>,
    ) {
        let id = pair_id("project_member", project, user);
        let on = self.project_members(project).contains(&user);
        let op = if on {
            Op::Delete {
                model: ModelKind::ProjectMember,
                id,
            }
        } else {
            Op::Insert {
                model: ModelKind::ProjectMember,
                id,
                fields: ProjectMember {
                    id,
                    project_id: project,
                    user_id: user,
                }
                .to_fields(),
            }
        };
        self.mutate(vec![op], cx);
    }

    /// Add or remove a team.
    pub(crate) fn toggle_project_team(
        &mut self,
        project: Uuid,
        team: Uuid,
        cx: &mut Context<Self>,
    ) {
        let id = pair_id("project_team", project, team);
        let on = self.project_teams(project).contains(&team);
        let op = if on {
            Op::Delete {
                model: ModelKind::ProjectTeam,
                id,
            }
        } else {
            Op::Insert {
                model: ModelKind::ProjectTeam,
                id,
                fields: ProjectTeam {
                    id,
                    project_id: project,
                    team_id: team,
                }
                .to_fields(),
            }
        };
        self.mutate(vec![op], cx);
    }

    /// Undo an archive.
    pub(crate) fn restore_project(&mut self, project: Uuid, cx: &mut Context<Self>) {
        let mut f = Fields::new();
        f.insert("archived_at".into(), Value::Null);
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Project,
                id: project,
                fields: f,
            }],
            cx,
        );
        self.toasts.push((
            i18n::t(i18n::MAC_PROJECTS_PROJECT_RESTORED).into(),
            web_time::Instant::now(),
        ));
    }

    /// The open inline menu, anchored under its chip.
    pub(crate) fn render_pd_menu(
        &mut self,
        project: Uuid,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.proj.pd_menu?;
        let t = theme(cx);
        let (lead, state) = self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Project, project);
            (
                r.and_then(|r| r.id_field("lead_id")),
                r.map(|r| r.int("state")),
            )
        });
        let key = match menu {
            PdMenu::Status => "pc-status",
            PdMenu::Lead => "pc-lead",
            PdMenu::Members => "pc-members",
            PdMenu::Teams => "pc-teams",
            PdMenu::Initiatives => "pc-initiatives",
            PdMenu::Priority => "pc-priority",
            PdMenu::Labels => "pc-labels",
            PdMenu::BlockedBy => "pc-blocked-by",
            PdMenu::Blocking => "pc-blocking",
        };
        let anchor = shared::popover::trigger(cx, key)?;
        let name = match menu {
            PdMenu::Status => i18n::t(i18n::MAC_PROJECTS_PROJECT_STATUS),
            PdMenu::Lead => i18n::t(i18n::MAC_PROJECTS_PROJECT_LEAD),
            PdMenu::Members => i18n::t(i18n::MAC_PROJECTS_PROJECT_MEMBERS),
            PdMenu::Teams => i18n::t(i18n::MAC_PROJECTS_PROJECT_TEAMS),
            PdMenu::Initiatives => i18n::t(i18n::MAC_PROJECTS_PROJECT_INITIATIVES),
            PdMenu::Priority => i18n::t(i18n::MAC_PROJECTS_PROJECT_PRIORITY),
            PdMenu::Labels => i18n::t(i18n::MAC_PROJECTS_PROJECT_LABELS),
            PdMenu::BlockedBy => i18n::t(i18n::MAC_PROJECTS_BLOCKED_BY),
            PdMenu::Blocking => i18n::t(i18n::MAC_PROJECTS_BLOCKING2),
        };
        let mut pop = ui::nav_menu("pd-people-menu", name, anchor, popover_shell(240., cx));
        let l = self.lookup.clone();
        let check = |cx: &App| icon("check", 12., theme(cx).colors.text_secondary);
        match menu {
            PdMenu::Priority | PdMenu::Labels | PdMenu::BlockedBy | PdMenu::Blocking => {
                pop = self.plan_menu_items(menu, project, pop, cx);
            }
            PdMenu::Status => {
                for st in PSTATE_ORDER {
                    let (name, kind) = pstatus(st);
                    let on = state == Some(st);
                    let row = menu_row(("pd-status", st as usize), false, cx)
                        .child(status_icon(kind, t.status_color(kind), 14.))
                        .child(div().flex_1().child(name))
                        .when(on, |d| d.child(check(cx)));
                    let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        this.set_project_state(project, st, cx)
                    });
                    pop = pop.item(ui::NavItem::new(row, set).choice(on).label(name));
                }
            }
            PdMenu::Lead | PdMenu::Members => {
                let members = self.project_members(project);
                let mut users: Vec<&UserInfo> = l.members().filter(|u| !u.is_agent).collect();
                users.sort_by(|a, b| a.name.cmp(&b.name));
                if menu == PdMenu::Lead {
                    let row = menu_row("pd-lead-none", false, cx)
                        .child(icon("circle-user-round", 16., t.colors.text_quaternary))
                        .child(div().flex_1().child(i18n::t(i18n::MAC_PROJECTS_NO_LEAD)))
                        .when(lead.is_none(), |d| d.child(check(cx)));
                    let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        this.set_project_lead(project, None, cx)
                    });
                    pop = pop.item(
                        ui::NavItem::new(row, set)
                            .choice(lead.is_none())
                            .label(i18n::t(i18n::MAC_PROJECTS_NO_LEAD)),
                    );
                }
                for (i, u) in users.into_iter().enumerate() {
                    let uid = u.id;
                    let on = if menu == PdMenu::Lead {
                        lead == Some(uid)
                    } else {
                        members.contains(&uid)
                    };
                    let row = menu_row(("pd-user", i), false, cx)
                        .child(avatar(&u.name, false, 16.))
                        .child(div().flex_1().min_w_0().truncate().child(u.name.clone()))
                        .child(if menu == PdMenu::Members {
                            picker_checkbox(on, cx).into_any_element()
                        } else if on {
                            check(cx).into_any_element()
                        } else {
                            div().into_any_element()
                        });
                    let pick = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        if menu == PdMenu::Lead {
                            this.set_project_lead(project, Some(uid), cx)
                        } else {
                            this.toggle_project_member(project, uid, cx)
                        }
                    });
                    let mut item = ui::NavItem::new(row, pick).label(u.name.clone());
                    item = if menu == PdMenu::Members {
                        item.keep_open().checked(on)
                    } else {
                        item.choice(on)
                    };
                    pop = pop.item(item);
                }
            }
            PdMenu::Initiatives => {
                if l.initiatives.is_empty() {
                    pop = pop.child(
                        div()
                            .h(px(32.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(i18n::t(i18n::MAC_PROJECTS_NO_INITIATIVES_YET)),
                    );
                }
                for (i, init) in l.initiatives.iter().enumerate() {
                    let iid = init.id;
                    let on = self.initiative_has_project(iid, project);
                    let row = menu_row(("pd-initiative-opt", i), false, cx)
                        .relative()
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe(format!("pd-initiative-opt-{iid}")))
                        })
                        .child(icon("target", 14., init.color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(init.name.clone()),
                        )
                        .child(picker_checkbox(on, cx));
                    let flip = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        let on = this.initiative_has_project(iid, project);
                        this.set_initiative_project(iid, project, !on, cx);
                    });
                    pop = pop.item(
                        ui::NavItem::new(row, flip)
                            .keep_open()
                            .checked(on)
                            .label(init.name.clone()),
                    );
                }
                let row = menu_row("pd-initiative-new", false, cx)
                    .child(icon("plus", 14., t.colors.text_tertiary))
                    .child(i18n::t(i18n::MAC_PROJECTS_NEW_INITIATIVE));
                let new = shared::popover::dismiss_with(cx, |this, window, cx| {
                    this.proj.pd_menu = None;
                    this.open_initiative_dialog(None, window, cx)
                });
                pop = pop.item(
                    ui::NavItem::new(row, new).label(i18n::t(i18n::MAC_PROJECTS_NEW_INITIATIVE2)),
                );
            }
            PdMenu::Teams => {
                let teams = self.project_teams(project);
                for (i, tm) in l.teams.iter().enumerate() {
                    let tid = tm.id;
                    let row = menu_row(("pd-team-opt", i), false, cx)
                        .child(icon("copy", 14., t.colors.text_tertiary))
                        .child(div().flex_1().min_w_0().truncate().child(tm.name.clone()))
                        .child(picker_checkbox(teams.contains(&tid), cx));
                    let flip = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        this.toggle_project_team(project, tid, cx)
                    });
                    pop = pop.item(
                        ui::NavItem::new(row, flip)
                            .keep_open()
                            .checked(teams.contains(&tid))
                            .label(tm.name.clone()),
                    );
                }
            }
        }
        Some(
            pop.max_height(px(360.))
                .page(format!("{menu:?}"))
                .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                    this.proj.pd_menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }
}
