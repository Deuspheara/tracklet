//! Command palette: open, filter items, run commands.
//! Owns: `impl Tracklet` methods for this concern. Entry points: open_palette, run_cmd.
use crate::app::{
    CopyField, ExportScope, GoKind, InitiativeCmd, IssueCmd, Overlay, PaletteCmd, PaletteItem,
    PickerKind, RelKind, Tracklet, focus_input,
};
use crate::data::View;
use crate::data::*;
use gpui::{Context, Window};
use model::*;
use sync_client::LocalStore;

impl Tracklet {
    /// One entry per team page, project, saved view and cycle, plus the "open …" dropdowns.
    pub(crate) fn page_palette_items(&self, act: &mut impl FnMut(&str, &str, PaletteCmd)) {
        let l = &self.lookup;
        for (label, hint, kind) in [
            ("Open project…", "O P", GoKind::Project),
            ("Open cycle…", "O C", GoKind::Cycle),
            ("Open view…", "O V", GoKind::View),
            ("Open initiative…", "O I", GoKind::Initiative),
        ] {
            act(label, hint, PaletteCmd::Pick(PickerKind::GoTo(kind)));
        }
        for t in &l.teams {
            for (page, view) in [
                ("issues", View::Team(t.id)),
                ("board", View::Board(t.id)),
                ("projects", View::TeamProjects(t.id)),
                ("cycles", View::TeamCycles(t.id)),
                ("views", View::TeamViews(t.id)),
                ("archive", View::Archive(t.id)),
            ] {
                act(
                    &format!("Go to {} {page}", t.name),
                    "",
                    PaletteCmd::Goto(view),
                );
            }
            if l.triage_on(t.id) {
                let label = format!("Go to {} triage", t.name);
                act(&label, "", PaletteCmd::Goto(View::Triage(t.id)));
            }
        }
        for i in &l.initiatives {
            act(
                &format!("Initiative: {}", i.name),
                "",
                PaletteCmd::Goto(View::Initiative(i.id)),
            );
        }
        for p in &l.projects {
            act(
                &format!("Project: {}", p.name),
                "",
                PaletteCmd::Goto(View::Project(p.id)),
            );
        }
        for (id, name, _) in &l.views {
            act(
                &format!("View: {name}"),
                "",
                PaletteCmd::Goto(View::Saved(*id)),
            );
        }
        for c in l.listed_cycles() {
            let team = l.team(c.team).map_or("Team", |t| t.name.as_str());
            act(
                &format!("Cycle: {team} · {}", c.name),
                "",
                PaletteCmd::Goto(View::Cycle(c.id)),
            );
        }
    }
    /// What can be done to the initiative (or the project's initiatives) on screen.
    fn initiative_palette_items(&self) -> Vec<PaletteItem> {
        use InitiativeCmd as C;
        let cmds: Vec<(&str, C)> = match self.view {
            View::Initiative(id) => match self.initiative(id) {
                Some(i) if i.deleted => vec![("Restore initiative", C::Restore(id))],
                Some(_) => vec![
                    ("Add or remove initiative projects…", C::Projects(id)),
                    ("Change initiative status…", C::ChangeStatus(id)),
                    ("Set initiative owner…", C::SetOwner(id)),
                    ("Set initiative priority…", C::SetPriority(id)),
                    ("Set initiative labels…", C::SetLabels(id)),
                    ("Set parent initiative…", C::SetParent(id)),
                    ("Add or remove sub-initiatives…", C::Subs(id)),
                    ("Post initiative update…", C::PostUpdate(id)),
                    ("Edit initiative…", C::Edit(id)),
                    ("Delete initiative", C::Delete(id)),
                ],
                None => vec![],
            },
            View::Project(id) => vec![("Set initiative…", C::OfProject(id))],
            _ => vec![],
        };
        cmds.into_iter()
            .map(|(label, c)| PaletteItem {
                label: label.into(),
                hint: String::new(),
                cmd: PaletteCmd::Initiative(c),
            })
            .collect()
    }
    /// CSV export of what is in front of the user, and import.
    fn transfer_palette_items(&self, act: &mut impl FnMut(&str, &str, PaletteCmd)) {
        if self.lists_issues() {
            let cmd = PaletteCmd::Export(ExportScope::View);
            act("Export this view as CSV…", "", cmd);
        }
        if !self.targets().is_empty() {
            let cmd = PaletteCmd::Export(ExportScope::Selection);
            act("Export selected issues as CSV…", "", cmd);
        }
        if let Some(team) = self.current_team().and_then(|t| self.lookup.team(t)) {
            let cmd = PaletteCmd::Export(ExportScope::Team(team.id));
            act(&format!("Export {} team as CSV…", team.name), "", cmd);
        }
        act("Import issues from CSV…", "", PaletteCmd::Import);
    }
    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = Overlay::Palette;
        self.palette.update(cx, |p, cx| p.set_text("", cx));
        self.palette_sel = 0;
        self.refresh_palette(cx);
        focus_input(&self.palette, window, cx);
        cx.notify();
    }
    pub fn refresh_palette(&mut self, cx: &mut Context<Self>) {
        let q = self.palette.read(cx).text().trim().to_lowercase();
        let l = self.lookup.clone();
        let mut items: Vec<PaletteItem> = vec![];
        let mut act = |label: &str, hint: &str, cmd: PaletteCmd| {
            items.push(PaletteItem {
                label: label.into(),
                hint: hint.into(),
                cmd,
            })
        };
        act("Create issue", "C", PaletteCmd::Create);
        self.template_palette_items(&mut act);
        act("Assign to…", "A", PaletteCmd::Pick(PickerKind::Assignee));
        act("Assign to me", "I", PaletteCmd::AssignMe);
        act("Change status…", "S", PaletteCmd::Pick(PickerKind::Status));
        act(
            "Change priority…",
            "P",
            PaletteCmd::Pick(PickerKind::Priority),
        );
        act("Add labels…", "L", PaletteCmd::Pick(PickerKind::Label));
        act("Set project…", "", PaletteCmd::Pick(PickerKind::Project));
        act("Set cycle…", "", PaletteCmd::Pick(PickerKind::Cycle));
        act(
            "Set milestone…",
            "",
            PaletteCmd::Pick(PickerKind::Milestone),
        );
        act(
            "Delegate to agent…",
            "",
            PaletteCmd::Pick(PickerKind::Delegate),
        );
        act("Set due date…", "D", PaletteCmd::Pick(PickerKind::Due));
        act("Set estimate…", "E", PaletteCmd::Pick(PickerKind::Estimate));
        act(
            "Set parent issue…",
            "",
            PaletteCmd::Pick(PickerKind::Parent),
        );
        act(
            "Remove parent (make top level)",
            "",
            PaletteCmd::Issue(IssueCmd::RemoveParent),
        );
        act(
            "Add sub-issue",
            "⇧C",
            PaletteCmd::Issue(IssueCmd::AddSubIssue),
        );
        act(
            "Start a coding agent…",
            "W O",
            PaletteCmd::Pick(PickerKind::Agent),
        );
        act(
            "Add relation…",
            "R",
            PaletteCmd::Pick(PickerKind::RelationType),
        );
        for k in [
            RelKind::BlockedBy,
            RelKind::Blocks,
            RelKind::Related,
            RelKind::Duplicate,
        ] {
            let label = match k {
                RelKind::BlockedBy => "Mark as blocked by…",
                RelKind::Blocks => "Mark as blocking…",
                RelKind::Related => "Add related issue…",
                _ => "Mark as duplicate of…",
            };
            act(label, "", PaletteCmd::Pick(PickerKind::Relation(k)));
        }
        act(
            "Duplicate issue",
            "⌘⇧D",
            PaletteCmd::Issue(IssueCmd::Duplicate),
        );
        act("Move to team…", "", PaletteCmd::Pick(PickerKind::Team));
        act("Remind me…", "", PaletteCmd::Pick(PickerKind::Reminder));
        act(
            "Make recurring…",
            "",
            PaletteCmd::Pick(PickerKind::Recurrence),
        );
        let subscribed = self
            .targets()
            .first()
            .is_some_and(|t| self.is_subscribed(*t));
        act(
            if subscribed {
                "Unsubscribe from issue"
            } else {
                "Subscribe to issue"
            },
            "⇧S",
            PaletteCmd::Issue(IssueCmd::Subscribe),
        );
        act(
            "Copy issue ID",
            "⌘⇧C",
            PaletteCmd::Issue(IssueCmd::Copy(CopyField::Id)),
        );
        act(
            "Copy issue title",
            "",
            PaletteCmd::Issue(IssueCmd::Copy(CopyField::Title)),
        );
        act("Archive issue", "E", PaletteCmd::Archive);
        act(
            "Unarchive issue",
            "",
            PaletteCmd::Issue(IssueCmd::Unarchive),
        );
        act("Delete issue…", "⌘⌫", PaletteCmd::Issue(IssueCmd::Delete));
        act("Undo", "⌘Z", PaletteCmd::Undo);
        act("Redo", "⇧⌘Z", PaletteCmd::Redo);
        act("Go to Inbox", "G I", PaletteCmd::Goto(View::Inbox));
        act("Go to My issues", "G M", PaletteCmd::Goto(View::MyIssues));
        act(
            "Go to Initiatives",
            "G N",
            PaletteCmd::Goto(View::Initiatives),
        );
        act(
            "New initiative…",
            "",
            PaletteCmd::Initiative(InitiativeCmd::New),
        );
        act(
            "Go to Documents",
            "",
            PaletteCmd::Goto(View::Documents(None)),
        );
        act("New document", "", PaletteCmd::NewDocument);
        act(
            "Copy link to a new issue like this",
            "",
            PaletteCmd::CopyNewIssueLink,
        );
        act("Go to Drafts", "", PaletteCmd::Goto(View::Drafts));
        act("Ask the agent", "", PaletteCmd::Goto(View::Agent(None)));
        act("Go to Pulse", "", PaletteCmd::Goto(View::Pulse));
        act("Go to Dashboards", "", PaletteCmd::Goto(View::Dashboards));
        act(
            "Connect an agent (MCP)",
            "",
            PaletteCmd::Goto(View::Settings(crate::data::SettingsPage::Connect)),
        );
        act(
            "Agent actions and approvals",
            "",
            PaletteCmd::Goto(View::Settings(crate::data::SettingsPage::AgentActions)),
        );
        act("Go to Projects", "G P", PaletteCmd::Goto(View::Projects));
        act("Go to Cycles", "G C", PaletteCmd::Goto(View::Cycles));
        act("Go to Views", "G W", PaletteCmd::Goto(View::Views));
        self.page_palette_items(&mut act);
        act("Filter: assigned to me", "", PaletteCmd::FilterMine);
        act("Filter: unassigned", "", PaletteCmd::FilterUnassigned);
        act("Filter: overdue", "", PaletteCmd::FilterOverdue);
        for k in 0..5 {
            act(
                &format!("Filter: status {}", kind_name(k)),
                "",
                PaletteCmd::FilterKind(k),
            );
        }
        for p in 1..5 {
            act(
                &format!("Filter: priority {}", priority_name(p)),
                "",
                PaletteCmd::FilterPriority(p),
            );
        }
        act("Clear filters", "", PaletteCmd::ClearFilter);
        act("Save current filter as view", "", PaletteCmd::SaveView);
        if self.insights_available() {
            let label = if self.insights.open {
                "Hide insights"
            } else {
                "Show insights (charts of this view)"
            };
            act(label, "\u{21e7}\u{2318}I", PaletteCmd::Insights);
        }
        act(
            "Roll over unfinished cycle issues",
            "",
            PaletteCmd::RollOverCycles,
        );
        self.transfer_palette_items(&mut act);
        self.nav_palette_items(&mut act);
        act("Toggle light / dark theme", "⇧⌘L", PaletteCmd::ToggleTheme);
        act("Toggle debug panel", "⌃⇧D", PaletteCmd::ToggleDebug);

        // With an issue in context its actions lead (stable partition).
        if !self.targets().is_empty() {
            let (mut a, b): (Vec<_>, Vec<_>) = items.into_iter().partition(|i| {
                !matches!(
                    i.cmd,
                    PaletteCmd::Pick(PickerKind::GoTo(_) | PickerKind::Template)
                ) && matches!(
                    i.cmd,
                    PaletteCmd::Pick(_)
                        | PaletteCmd::Issue(_)
                        | PaletteCmd::AssignMe
                        | PaletteCmd::Archive
                )
            });
            a.extend(b);
            items = a;
        }
        // The commands of an initiative or project page lead.
        let mut here = self.initiative_palette_items();
        here.append(&mut items);
        let items = here;
        use fuzzy_matcher::FuzzyMatcher;
        let m = fuzzy_matcher::skim::SkimMatcherV2::default();
        let mut scored: Vec<(i64, PaletteItem)> = if q.is_empty() {
            items.into_iter().take(14).map(|i| (0, i)).collect()
        } else {
            items
                .into_iter()
                .filter_map(|i| m.fuzzy_match(&i.label.to_lowercase(), &q).map(|s| (s, i)))
                .collect()
        };
        scored.sort_by_key(|x| std::cmp::Reverse(x.0));
        let mut out: Vec<PaletteItem> = scored.into_iter().take(8).map(|x| x.1).collect();
        // Issues: local full-text search (FTS5), instant.
        if q.len() >= 2 {
            let mut store = self.store.clone();
            if let Ok(ids) = store.search(&q, 8) {
                let found: Vec<PaletteItem> = self.sync.read(|c| {
                    ids.iter()
                        .filter_map(|id| live_issue(&c.pool, *id))
                        .map(|r| PaletteItem {
                            label: format!("{}  {}", l.identifier(r), r.str("title")),
                            hint: "issue".into(),
                            cmd: PaletteCmd::Open(r.id),
                        })
                        .collect()
                });
                out.extend(found);
            }
        }
        self.palette_items = out;
        self.palette_sel = 0;
        cx.notify();
    }
    pub fn run_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.palette_items.get(self.palette_sel).cloned() else {
            return;
        };
        self.close_overlay(window, cx);
        self.run_cmd(item.cmd, window, cx);
    }
    pub fn run_cmd(&mut self, cmd: PaletteCmd, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            PaletteCmd::Create => self.open_create(None, window, cx),
            PaletteCmd::Undo => self.undo(cx),
            PaletteCmd::Redo => self.redo(cx),
            PaletteCmd::ToggleTheme => {
                let t = ui::theme(cx).toggled();
                ui::set_theme(t, cx);
                cx.notify();
            }
            PaletteCmd::ToggleDebug => {
                self.debug = !self.debug;
                cx.notify();
            }
            PaletteCmd::Goto(v) => self.set_view(v, window, cx),
            PaletteCmd::Open(id) => {
                if let Some(team) = self.sync.read(|c| {
                    c.pool
                        .get(ModelKind::Issue, id)
                        .and_then(|r| r.id_field("team_id"))
                }) {
                    if !matches!(self.view, View::Team(t) if t == team) {
                        self.set_view(View::Team(team), window, cx);
                    }
                    if let Some(ix) = self.query.ids().iter().position(|x| *x == id) {
                        self.cursor = ix;
                        if let Some(p) = self.issue_pos.get(ix) {
                            self.list_state.scroll_to_reveal_item(*p);
                        }
                    }
                    self.open_detail(id, window, cx);
                }
            }
            PaletteCmd::Pick(k) => {
                let page = !matches!(k, PickerKind::Due);
                self.open_picker(k, window, cx);
                if let Some(p) = &mut self.picker
                    && page
                {
                    p.in_palette = true;
                    p.anchor = None;
                }
            }
            PaletteCmd::Issue(c) => self.run_issue_cmd(c, window, cx),
            PaletteCmd::AssignMe => {
                let me = self.me;
                let targets = self.targets();
                self.set_field(&targets, "assignee_id", Value::Id(me), cx);
                self.multi.clear();
            }
            PaletteCmd::ClearFilter => {
                self.filter = Filter::default();
                self.rebuild_query(cx);
                cx.notify();
            }
            PaletteCmd::FilterMine => self.apply_filter(|f, me| f.assignee = Some(me), cx),
            PaletteCmd::FilterUnassigned => self.apply_filter(|f, _| f.unassigned = true, cx),
            PaletteCmd::FilterOverdue => self.apply_filter(|f, _| f.overdue = true, cx),
            PaletteCmd::FilterKind(k) => self.apply_filter(
                move |f, _| {
                    if !f.kinds.remove(&k) {
                        f.kinds.insert(k);
                    }
                },
                cx,
            ),
            PaletteCmd::FilterPriority(p) => {
                self.apply_filter(move |f, _| f.priority = Some(p), cx)
            }
            PaletteCmd::SaveView => self.save_view(cx),
            PaletteCmd::Insights => self.toggle_insights(true, window, cx),
            PaletteCmd::Archive => self.archive_targets(cx),
            PaletteCmd::Export(ExportScope::View) => self.export_view(cx),
            PaletteCmd::Export(ExportScope::Selection) => self.export_selection(cx),
            PaletteCmd::Export(ExportScope::Team(team)) => self.export_team(team, cx),
            PaletteCmd::Import => self.open_import(window, cx),
            PaletteCmd::FromTemplate(id) => self.open_create_from_template(id, window, cx),
            PaletteCmd::NewTemplate => {
                let team = self.view.team();
                self.open_template_editor(None, team, window, cx)
            }
            PaletteCmd::NewDocument => {
                let home = crate::app::DocHome {
                    team: self.view.team(),
                    project: match self.view {
                        View::Project(p) => Some(p),
                        _ => None,
                    },
                    issue: self.detail.as_ref().map(|d| d.id),
                };
                self.create_document(home, None, window, cx)
            }
            PaletteCmd::CopyNewIssueLink => self.copy_new_issue_link(cx),
            PaletteCmd::RollOverCycles => self.roll_over_cycles(cx),
            PaletteCmd::Nav(c) => self.run_nav_cmd(c, window, cx),
            PaletteCmd::Initiative(c) => self.run_initiative_cmd(c, window, cx),
        }
    }
}
