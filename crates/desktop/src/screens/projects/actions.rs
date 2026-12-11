//! Project mutations and navigation: open, open dialog, save, archive, close.
//! Owns: `open_project`, `open_project_dialog`, `close_project_dialog`, `submit_project_dialog`, `save_project`, `archive_project`.
//! All writes go through `Tracklet::mutate`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// The dialogs share the `name` and `summary` inputs, so each one says what they are for.
    pub(crate) fn set_dialog_hints(
        &mut self,
        name: &'static str,
        summary: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.proj
            .name
            .update(cx, |i, cx| i.set_placeholder(name, cx));
        self.proj
            .summary
            .update(cx, |i, cx| i.set_placeholder(summary, cx));
    }

    // ------------------------------------------------------------------ navigation
    /// Navigate to a project detail page.
    pub(crate) fn open_project(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        self.proj.tab = DetailTab::Overview;
        self.proj.menu = None;
        self.set_view(View::Project(id), window, cx);
    }

    // ------------------------------------------------------------------ dialog
    /// Open the create (`None`) or edit dialog for a project.
    pub(crate) fn open_project_dialog(
        &mut self,
        id: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (mut name, mut summary, mut start, mut target) =
            (String::new(), String::new(), String::new(), String::new());
        self.proj.p_color = hex_string(COLOR_CHOICES[6]);
        self.proj.p_state = 0;
        self.proj.p_icon = None;
        self.proj.p_lead = Some(self.me);
        if let Some(id) = id {
            if let Some(r) = self
                .sync
                .read(|c| c.pool.get(ModelKind::Project, id).cloned())
            {
                name = r.str("name").into();
                summary = r.str("summary").into();
                start = r
                    .get("start_date")
                    .and_then(Value::as_int)
                    .map(iso_day)
                    .unwrap_or_default();
                target = r
                    .get("target_date")
                    .and_then(Value::as_int)
                    .map(iso_day)
                    .unwrap_or_default();
                self.proj.p_color = r.str("color").into();
                self.proj.p_state = r.int("state");
                self.proj.p_lead = r.id_field("lead_id");
                self.proj.p_icon = Some(self.sync.read(|c| icon_of(c, id)));
            }
        } else {
            start = iso_day(today());
        }
        self.proj.error = None;
        self.proj.menu = None;
        self.proj.dlg = Some(Dlg::Project(id));
        self.set_dialog_hints(
            i18n::t(i18n::MAC_PROJECTS_PROJECT_NAME),
            i18n::t(i18n::MAC_PROJECTS_ADD_ASHORT_SUMMARY),
            cx,
        );
        self.proj.name.update(cx, |i, cx| i.set_text(&name, cx));
        self.proj
            .summary
            .update(cx, |i, cx| i.set_text(&summary, cx));
        self.proj.start.update(cx, |i, cx| i.set_text(&start, cx));
        self.proj.target.update(cx, |i, cx| i.set_text(&target, cx));
        let inp = self.proj.name.clone();
        inp.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    /// Dismiss the project dialog without saving.
    pub(crate) fn close_project_dialog(&mut self, cx: &mut Context<Self>) {
        self.init_ui.menu = None;
        self.proj.dlg = None;
        self.proj.error = None;
        cx.notify();
    }

    /// Validate and save the project dialog.
    pub(crate) fn submit_project_dialog(&mut self, cx: &mut Context<Self>) {
        match self.proj.dlg {
            Some(Dlg::Project(id)) => self.save_project(id, cx),
            Some(Dlg::Cycle(id)) => self.save_cycle(id, cx),
            Some(Dlg::Rollover(from)) => self.roll_over_cycle(from, cx),
            Some(Dlg::Milestone(p, id)) => self.save_milestone(p, id, cx),
            Some(Dlg::Update(p)) => self.post_project_update(p, cx),
            Some(Dlg::CycleRule(team)) => self.save_cycle_rule(team, cx),
            Some(Dlg::SaveView(id)) => self.submit_view_dialog(id, cx),
            Some(Dlg::AddToCycle(c)) => self.add_selected_to_cycle(c, cx),
            Some(Dlg::Initiative(d)) => self.submit_initiative_dialog(d, cx),
            Some(Dlg::Triage(action)) => self.submit_triage_dialog(action, cx),
            Some(Dlg::DescriptionVersion {
                version,
                deleting: true,
                ..
            }) => self.delete_description_version(version, cx),
            Some(Dlg::DescriptionVersion { .. }) => self.close_project_dialog(cx),
            None => {}
        }
    }

    fn save_project(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        let name = self.proj.name.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.proj.error = Some(i18n::t(i18n::MAC_PROJECTS_NAME_IS_REQUIRED).into());
            cx.notify();
            return;
        }
        let parse = |s: &str| -> Result<Option<i64>, ()> {
            if s.trim().is_empty() {
                Ok(None)
            } else {
                parse_day(s).map(Some).ok_or(())
            }
        };
        let (Ok(start), Ok(target)) = (
            parse(self.proj.start.read(cx).text()),
            parse(self.proj.target.read(cx).text()),
        ) else {
            self.proj.error = Some(i18n::t(i18n::MAC_PROJECTS_DATES_FORM).into());
            cx.notify();
            return;
        };
        if let (Some(s), Some(t)) = (start, target)
            && t < s
        {
            self.proj.error = Some(i18n::t(i18n::MAC_PROJECTS_TARGET_BEFORE_START).into());
            cx.notify();
            return;
        }
        let summary = self.proj.summary.read(cx).text().trim().to_string();
        let nid = id.unwrap_or_else(|| self.sync.with_core(|c| c.new_id()));
        let op = if id.is_some() {
            let mut f = Fields::new();
            f.insert("name".into(), Value::Str(name.clone()));
            f.insert("summary".into(), Value::Str(summary));
            f.insert("state".into(), Value::Int(self.proj.p_state));
            f.insert("color".into(), Value::Str(self.proj.p_color.clone()));
            f.insert(
                "lead_id".into(),
                self.proj.p_lead.map_or(Value::Null, Value::Id),
            );
            f.insert("start_date".into(), start.map_or(Value::Null, Value::Int));
            f.insert("target_date".into(), target.map_or(Value::Null, Value::Int));
            Op::Update {
                model: ModelKind::Project,
                id: nid,
                fields: f,
            }
        } else {
            Op::Insert {
                model: ModelKind::Project,
                id: nid,
                fields: Project {
                    id: nid,
                    name: name.clone(),
                    summary,
                    state: self.proj.p_state,
                    lead_id: self.proj.p_lead,
                    start_date: start,
                    target_date: target,
                    color: self.proj.p_color.clone(),
                    archived_at: None,
                }
                .to_fields(),
            }
        };
        let mut ops = vec![op];
        if let Some(icon) = self.proj.p_icon {
            let exists = self.sync.read(|c| {
                c.pool
                    .get(ModelKind::ProjectIcon, model::project_icon_id(nid))
                    .is_some()
            });
            ops.push(icon_op(exists, nid, icon));
        }
        self.mutate(ops, cx);
        // Added from a team's project list: the project belongs to that team.
        if id.is_none()
            && let View::TeamProjects(team) = self.view
        {
            self.toggle_project_team(nid, team, cx);
        }
        // Added from an initiative's page: the project belongs to it.
        if id.is_none()
            && let View::Initiative(initiative) = self.view
        {
            self.set_initiative_project(initiative, nid, true, cx);
        }
        self.proj.dlg = None;
        self.toasts.push((
            if id.is_some() {
                i18n::fill(i18n::t(i18n::MAC_PROJECTS_SAVED_NAME), "name", &name)
            } else {
                i18n::fill(i18n::t(i18n::MAC_PROJECTS_CREATED_NAME), "name", &name)
            },
            Instant::now(),
        ));
        cx.notify();
    }

    /// Archive (soft delete) a project; its issues keep the link.
    pub(crate) fn archive_project(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut f = Fields::new();
        f.insert("archived_at".into(), Value::Int(display_now_ms()));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Project,
                id,
                fields: f,
            }],
            cx,
        );
        self.toasts.push((
            i18n::t(i18n::MAC_PROJECTS_PROJECT_ARCHIVED).into(),
            Instant::now(),
        ));
        self.set_view(View::Projects, window, cx);
    }
}
