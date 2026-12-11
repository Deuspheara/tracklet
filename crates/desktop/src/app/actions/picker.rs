//! Property picker popover: open, filter, apply, close.
//! Owns: `impl Tracklet` methods for this concern. Entry points: open_picker, apply_picker.
use crate::app::{
    DateUi, Opt, Overlay, Picker, PickerKind, RelKind, Tracklet, focus_input, number_hint,
};
use crate::data::*;
use gpui::{App, AppContext as _, Context, Window};
use model::*;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    pub fn open_picker(&mut self, kind: PickerKind, window: &mut Window, cx: &mut Context<Self>) {
        self.open_picker_inner(kind, None, window, cx)
    }

    /// Open a picker acting on explicit issues (context menu rows, sub-issue rows).
    pub fn open_picker_for(
        &mut self,
        kind: PickerKind,
        targets: Vec<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_picker_inner(kind, Some(targets), window, cx)
    }

    fn open_picker_inner(
        &mut self,
        kind: PickerKind,
        explicit: Option<Vec<Uuid>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.triage_pick = false;
        if let PickerKind::GoTo(go) = kind {
            return self.open_switcher(go, window, cx);
        }
        let for_create = self.overlay == Overlay::Create && self.create.is_some();
        let targets = if for_create {
            vec![]
        } else {
            explicit.unwrap_or_else(|| self.targets())
        };
        // The cursor may rest on an issue inside a collapsed group: not something to act on.
        let hidden = !for_create && self.multi.is_empty() && self.detail.is_none();
        // Templates start a new issue: nothing needs to be selected.
        let standalone = matches!(kind, PickerKind::Template);
        if (targets.is_empty() || (hidden && self.cursor_hidden())) && !for_create && !standalone {
            self.toasts
                .push(("Select an issue first".into(), Instant::now()));
            cx.notify();
            return;
        }
        let l = self.lookup.clone();
        let (team, cur) = if let (true, Some(c)) = (for_create, &self.create) {
            let mut f = Fields::new();
            let default = l.default_state(c.team).filter(|_| c.template.is_none());
            if let Some(s) = c.state.or(default) {
                f.insert("state_id".into(), Value::Id(s));
            }
            f.insert("priority".into(), Value::Int(c.priority));
            if let Some(a) = c.assignee {
                f.insert("assignee_id".into(), Value::Id(a));
            }
            if let Some(p) = c.project {
                f.insert("project_id".into(), Value::Id(p));
            }
            f.insert("label_ids".into(), Value::Ids(c.labels.clone()));
            if let Some(d) = c.due {
                f.insert("due_date".into(), Value::Int(d));
            }
            if let Some(e) = c.estimate {
                f.insert("estimate".into(), Value::Int(e));
            }
            if let Some(p) = c.parent {
                f.insert("parent_id".into(), Value::Id(p));
            }
            (Some(c.team), Row::new(ModelKind::Issue, Uuid::nil(), f))
        } else if standalone {
            let none = Row::new(ModelKind::Issue, Uuid::nil(), Fields::new());
            (self.current_team(), none)
        } else {
            let first = targets[0];
            let (team, cur) = self.sync.read(|c| {
                let r = c.pool.get(ModelKind::Issue, first);
                (r.and_then(|r| r.id_field("team_id")), r.cloned())
            });
            (
                team,
                cur.unwrap_or_else(|| Row::new(ModelKind::Issue, first, Fields::new())),
            )
        };
        // Clicked properties set this again right after opening.
        self.list_ui.picker_anchor = None;
        let anchor = self
            .picker_target(&kind, for_create, cx)
            .map(|(t, _)| t.bounds().bottom_left());
        let mut all: Vec<Opt> = vec![];
        match kind {
            PickerKind::Template => {
                all = self.template_opts(for_create);
                if all.is_empty() {
                    self.toasts.push((
                        "No templates yet: create one in Settings > Templates".into(),
                        Instant::now(),
                    ));
                    cx.notify();
                    return;
                }
            }
            PickerKind::TemplateScope => all = self.template_scope_opts(),
            PickerKind::Status => {
                // A template may leave the status to the team.
                if for_create && self.create.as_ref().is_some_and(|c| c.template.is_some()) {
                    all.push(Opt {
                        label: "Default status".into(),
                        value: Value::Null,
                        kind: -1,
                        color: None,
                        active: cur.id_field("state_id").is_none(),
                        toggle: None,
                    });
                }
                for sid in team
                    .and_then(|t| l.states_by_team.get(&t))
                    .cloned()
                    .unwrap_or_default()
                {
                    let s = &l.states[&sid];
                    all.push(Opt {
                        label: s.name.clone(),
                        value: Value::Id(sid),
                        kind: s.kind,
                        color: Some(s.color),
                        active: cur.id_field("state_id") == Some(sid),
                        toggle: None,
                    });
                }
            }
            PickerKind::Priority => {
                for p in 0..5 {
                    all.push(Opt {
                        label: priority_label(p).into(),
                        value: Value::Int(p),
                        kind: p,
                        color: None,
                        active: cur.int("priority") == p,
                        toggle: None,
                    });
                }
            }
            PickerKind::Assignee | PickerKind::Delegate => {
                let delegate = matches!(kind, PickerKind::Delegate);
                let field = if delegate {
                    "delegate_agent_id"
                } else {
                    "assignee_id"
                };
                all.push(Opt {
                    label: if delegate {
                        "No agent".into()
                    } else {
                        "No assignee".into()
                    },
                    value: Value::Null,
                    kind: -1,
                    color: None,
                    active: cur.id_field(field).is_none(),
                    toggle: None,
                });
                let mut users: Vec<&UserInfo> = l
                    .users
                    .values()
                    .filter(|u| u.is_agent == delegate)
                    .collect();
                users.sort_by(|a, b| a.name.cmp(&b.name));
                if !delegate {
                    users.sort_by_key(|u| u.id != self.me);
                }
                for u in users {
                    all.push(Opt {
                        label: if u.id == self.me {
                            format!("{} (you)", u.name)
                        } else {
                            u.name.clone()
                        },
                        value: Value::Id(u.id),
                        kind: if u.is_agent { -3 } else { -2 },
                        color: None,
                        active: cur.id_field(field) == Some(u.id),
                        toggle: None,
                    });
                }
            }
            PickerKind::Label => {
                let mut labels: Vec<&LabelInfo> = l
                    .labels
                    .values()
                    .filter(|lb| team.is_none_or(|t| l.label_fits(lb.id, t)))
                    .collect();
                labels.sort_by(|a, b| a.name.cmp(&b.name));
                for lb in labels {
                    all.push(Opt {
                        label: lb.name.clone(),
                        value: Value::Null,
                        kind: -4,
                        color: Some(lb.color),
                        active: cur.ids("label_ids").contains(&lb.id),
                        toggle: Some(lb.id),
                    });
                }
                all.sort_by_key(|o| !o.active);
            }
            PickerKind::Project => {
                all.push(Opt {
                    label: "No project".into(),
                    value: Value::Null,
                    kind: -1,
                    color: None,
                    active: cur.id_field("project_id").is_none(),
                    toggle: None,
                });
                for p in &l.projects {
                    all.push(Opt {
                        label: p.name.clone(),
                        value: Value::Id(p.id),
                        kind: -4,
                        color: Some(p.color),
                        active: cur.id_field("project_id") == Some(p.id),
                        toggle: None,
                    });
                }
            }
            PickerKind::Cycle => {
                all.push(Opt {
                    label: "No cycle".into(),
                    value: Value::Null,
                    kind: -1,
                    color: None,
                    active: cur.id_field("cycle_id").is_none(),
                    toggle: None,
                });
                for cy in l.listed_cycles().filter(|c| Some(c.team) == team) {
                    all.push(Opt {
                        label: format!(
                            "{} · {} – {}",
                            cy.name,
                            fmt_day(cy.starts),
                            fmt_day(cy.ends)
                        ),
                        value: Value::Id(cy.id),
                        kind: -1,
                        color: None,
                        active: cur.id_field("cycle_id") == Some(cy.id),
                        toggle: None,
                    });
                }
            }
            PickerKind::Due | PickerKind::GoTo(_) => {}
            PickerKind::Recurrence => all = self.recurrence_opts(for_create),
            PickerKind::Reminder => all = self.reminder_opts(&targets),
            PickerKind::Agent => {
                let last = self.default_agent();
                for (i, tool) in self.agent_tools().into_iter().enumerate() {
                    all.push(Opt {
                        label: tool.name().into(),
                        value: Value::Int(i as i64),
                        kind: -1,
                        color: None,
                        active: last == Some(tool),
                        toggle: None,
                    });
                }
            }
            PickerKind::Team => {
                for tm in &l.teams {
                    all.push(Opt {
                        label: format!("{}  {}", tm.key, tm.name),
                        value: Value::Id(tm.id),
                        kind: -1,
                        color: None,
                        active: team == Some(tm.id),
                        toggle: None,
                    });
                }
            }
            PickerKind::Estimate => {
                let scale = self.estimate_scale(team);
                let cur_e = cur.get("estimate").and_then(Value::as_int);
                all.push(Opt {
                    label: "No estimate".into(),
                    value: Value::Null,
                    kind: -1,
                    color: None,
                    active: cur_e.is_none(),
                    toggle: None,
                });
                for v in scale.values() {
                    all.push(Opt {
                        label: scale.long(*v),
                        value: Value::Int(*v),
                        kind: -6,
                        color: None,
                        active: cur_e == Some(*v),
                        toggle: None,
                    });
                }
            }
            PickerKind::Parent | PickerKind::Relation(_) => {
                let issue = targets.first().copied().unwrap_or_default();
                all = self.issue_search_opts(issue, "", matches!(kind, PickerKind::Parent), cx);
            }
            PickerKind::Milestone => {
                let project = cur.id_field("project_id");
                all = self
                    .milestone_picker_opts(targets.first().copied().unwrap_or_default(), project);
                if all.is_empty() {
                    self.toasts
                        .push(("Add the issue to a project first".into(), Instant::now()));
                    cx.notify();
                    return;
                }
            }
            PickerKind::RelationType => {
                for (i, k) in RelKind::ALL.into_iter().enumerate() {
                    all.push(Opt {
                        label: k.label().into(),
                        value: Value::Int(i as i64),
                        kind: -7,
                        color: None,
                        active: false,
                        toggle: None,
                    });
                }
            }
        }
        let placeholder = match kind {
            PickerKind::Status => "Change status…",
            PickerKind::Priority => "Set priority to…",
            PickerKind::Assignee => "Assign to…",
            PickerKind::Delegate => "Delegate to agent…",
            PickerKind::Label => "Change or add labels…",
            PickerKind::Project => "Set project…",
            PickerKind::Cycle => "Set cycle…",
            PickerKind::Milestone => "Set milestone…",
            PickerKind::Due => "Type a date: fri, next month, 12 dec…",
            PickerKind::Team => "Move to team…",
            PickerKind::Template => "Use template…",
            PickerKind::TemplateScope => "Template of…",
            PickerKind::Estimate => "Set estimate…",
            PickerKind::Parent => "Set parent issue…",
            PickerKind::RelationType => "Add relation…",
            PickerKind::Relation(RelKind::Blocks) => "Blocks which issue…",
            PickerKind::Relation(RelKind::BlockedBy) => "Blocked by which issue…",
            PickerKind::Relation(RelKind::Related) => "Related to which issue…",
            PickerKind::Relation(_) => "Duplicate of which issue…",
            PickerKind::GoTo(_) => "Go to…",
            PickerKind::Agent => "Start which agent…",
            PickerKind::Recurrence => "Repeat…",
            PickerKind::Reminder => "Remind me…",
        };
        let input = cx.new(|cx| TextInput::new(cx, placeholder, false));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Self, _i, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { .. } => this.on_picker_input(window, cx),
                TextInputEvent::Submit => this.apply_picker(window, cx),
                TextInputEvent::Cancel => this.close_picker(window, cx),
                _ => {}
            },
        );
        focus_input(&input, window, cx);
        let is_label = matches!(kind, PickerKind::Label);
        let date = matches!(kind, PickerKind::Due).then(|| {
            let current = cur.get("due_date").and_then(Value::as_int);
            DateUi {
                current,
                cursor: current.unwrap_or_else(today),
            }
        });
        self.picker = Some(Picker {
            kind,
            targets,
            input,
            shown: all.clone(),
            sel: if is_label {
                0
            } else {
                all.iter().position(|o| o.active).unwrap_or(0)
            },
            all,
            for_create,
            in_palette: false,
            anchor,
            date,
            query: String::new(),
            _sub: sub,
        });
        self.overlay = Overlay::Picker;
        cx.notify();
    }
    /// The search text changed: a row's number picks it, anything else filters the rows.
    pub(in crate::app) fn on_picker_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.numbered_row(cx) {
            if let Some(p) = &mut self.picker {
                p.sel = row;
            }
            return self.apply_picker(window, cx);
        }
        self.refilter_picker(cx)
    }
    /// The row whose number is the first thing typed into the search.
    fn numbered_row(&self, cx: &App) -> Option<usize> {
        let p = self.picker.as_ref().filter(|p| p.query.is_empty())?;
        let typed = p.input.read(cx).text();
        p.shown
            .iter()
            .enumerate()
            .position(|(i, o)| number_hint(&p.kind, i, o).is_some_and(|n| n == typed))
    }
    fn refilter_picker(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.picker {
            p.query = p.input.read(cx).text().to_string();
        }
        if self.refilter_special_picker(cx) {
            return;
        }
        let Some(p) = &mut self.picker else { return };
        let q = p.input.read(cx).text().to_lowercase();
        p.shown = p
            .all
            .iter()
            .filter(|o| q.is_empty() || o.label.to_lowercase().contains(&q))
            .cloned()
            .collect();
        // Labels: offer to create one when nothing matches the query exactly.
        if matches!(p.kind, PickerKind::Label)
            && !q.is_empty()
            && !p.all.iter().any(|o| o.label.to_lowercase() == q)
        {
            let name = p.input.read(cx).text().trim().to_string();
            p.shown.push(Opt {
                label: format!("Create label \"{name}\""),
                value: Value::Str(name),
                kind: -5,
                color: None,
                active: false,
                toggle: None,
            });
        }
        p.sel = 0;
        cx.notify();
    }
    pub fn apply_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.picker.as_ref().map(|p| &p.kind), Some(PickerKind::Due)) {
            return self.apply_date_picker(None, window, cx);
        }
        let Some(p) = &self.picker else { return };
        let Some(opt) = p.shown.get(p.sel).cloned() else {
            return;
        };
        let (kind, targets) = (p.kind.clone(), p.targets.clone());
        if opt.kind == -5 {
            // "Create label": insert it, then apply it to the targets / the draft.
            let name = opt.value.as_str().unwrap_or_default().to_string();
            if let Some(label) = self.create_label(&name, targets.first().copied(), cx) {
                if let Some(c) = &mut self.create {
                    c.labels.push(label);
                } else {
                    self.toggle_label(&targets, label, cx);
                }
            }
            self.close_picker(window, cx);
            return;
        }
        if p.for_create {
            self.apply_create_picker(kind, opt, window, cx);
            return;
        }
        match kind {
            PickerKind::Template => {
                self.picker = None;
                self.overlay = Overlay::None;
                if let Some(id) = opt.value.as_id() {
                    self.open_create_from_template(id, window, cx);
                }
                return;
            }
            PickerKind::TemplateScope => {}
            PickerKind::Status => self.set_field(&targets, "state_id", opt.value, cx),
            PickerKind::Priority => self.set_field(&targets, "priority", opt.value, cx),
            PickerKind::Assignee => self.set_field(&targets, "assignee_id", opt.value, cx),
            PickerKind::Delegate => self.set_field(&targets, "delegate_agent_id", opt.value, cx),
            PickerKind::Project => self.set_field(&targets, "project_id", opt.value, cx),
            PickerKind::Cycle => self.set_field(&targets, "cycle_id", opt.value, cx),
            PickerKind::Milestone => self.apply_milestone_pick(&targets, &opt.value, cx),
            PickerKind::Due => {}
            PickerKind::GoTo(go) => {
                if let Some(id) = opt.value.as_id() {
                    self.apply_switch(go, id, window, cx);
                }
                return;
            }
            PickerKind::Agent => {
                let tools = self.agent_tools();
                let picked = opt.value.as_int().and_then(|i| tools.get(i as usize));
                self.close_overlay(window, cx);
                if let Some(tool) = picked.copied() {
                    self.start_agent(Some(tool), window, cx);
                }
                return;
            }
            PickerKind::Reminder => return self.pick_reminder(&targets, &opt.value, window, cx),
            PickerKind::Recurrence => {
                return self.pick_recurrence(&targets, &opt.value, window, cx);
            }
            PickerKind::Team => {
                if let (Some(to), Some(id)) = (opt.value.as_id(), targets.first().copied()) {
                    let moved = self.move_issue_to_team(id, to, cx);
                    let was_open = self.detail.as_ref().map(|d| d.id) == Some(id);
                    self.close_overlay(window, cx);
                    if was_open && let Some(n) = moved {
                        self.open_detail(n, window, cx);
                    }
                    return;
                }
            }
            PickerKind::Estimate => self.set_estimate(&targets, opt.value.as_int(), cx),
            PickerKind::Parent => self.set_parent(&targets, opt.value.as_id(), cx),
            PickerKind::RelationType => {
                let rk = RelKind::ALL[opt.value.as_int().unwrap_or(0).clamp(0, 3) as usize];
                return self.advance_relation_picker(rk, window, cx);
            }
            PickerKind::Relation(_) if std::mem::take(&mut self.triage_pick) => {
                if let Some(original) = opt.value.as_id() {
                    self.close_overlay(window, cx);
                    self.picked_original(targets, original, cx);
                    return;
                }
            }
            PickerKind::Relation(rk) => {
                if let Some(other) = opt.value.as_id() {
                    for t in &targets {
                        self.add_relation(*t, other, rk, cx);
                    }
                }
            }
            PickerKind::Label => {
                if let Some(l) = opt.toggle {
                    self.toggle_label(&targets, l, cx);
                }
                // labels toggle in place; keep the picker open
                let mut keep = true;
                if let Some(p) = &mut self.picker {
                    for o in p.all.iter_mut().chain(p.shown.iter_mut()) {
                        if o.toggle == opt.toggle {
                            o.active = !o.active;
                        }
                    }
                } else {
                    keep = false;
                }
                if keep {
                    cx.notify();
                    return;
                }
            }
        }
        // Editing a row outside the selection keeps the selection.
        if !matches!(kind, PickerKind::Label) && targets.iter().any(|t| self.multi.contains(t)) {
            self.multi.clear();
            self.list_ui.drop_anchor();
        }
        self.close_overlay(window, cx);
    }

    /// Close only the picker: back to the create modal or the palette when it came from there.
    pub fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (c, p) = self
            .picker
            .as_ref()
            .map_or((false, false), |p| (p.for_create, p.in_palette));
        self.picker = None;
        if c && self.create.is_some() {
            self.overlay = Overlay::Create;
            if let Some(cr) = &self.create {
                focus_input(&cr.title, window, cx);
            }
            cx.notify();
        } else if p {
            self.open_palette(window, cx);
        } else {
            self.close_overlay(window, cx);
        }
    }
}
