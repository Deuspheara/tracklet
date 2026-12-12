//! Command palette: open, filter items, run commands.
//! Owns: `impl Tracklet` methods for this concern. Entry points: open_palette, run_cmd.
use crate::app::{
    CopyField, ExportScope, InitiativeCmd, IssueCmd, Overlay, PaletteCmd, PaletteItem, PickerKind,
    RelKind, Tracklet, focus_input,
};
use crate::data::View;
use crate::data::*;
use crate::i18n;
use gpui::{Context, Window};
use model::*;
use sync_client::LocalStore;

impl Tracklet {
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
        let deletable = self.may_delete_issues(&self.targets());
        let mut act = |label: &str, hint: &str, cmd: PaletteCmd| {
            items.push(PaletteItem {
                label: label.into(),
                hint: hint.into(),
                cmd,
            })
        };
        act(
            i18n::t(i18n::MAC_SHELL_CREATE_ISSUE),
            "C",
            PaletteCmd::Create,
        );
        self.template_palette_items(&mut act);
        act(
            i18n::t(i18n::MAC_SHELL_ASSIGN_TO),
            "A",
            PaletteCmd::Pick(PickerKind::Assignee),
        );
        act(
            i18n::t(i18n::MAC_SHELL_ASSIGN_TO_ME),
            "I",
            PaletteCmd::AssignMe,
        );
        act(
            i18n::t(i18n::MAC_SHELL_CHANGE_STATUS),
            "S",
            PaletteCmd::Pick(PickerKind::Status),
        );
        act(
            i18n::t(i18n::MAC_SHELL_CHANGE_PRIORITY),
            "P",
            PaletteCmd::Pick(PickerKind::Priority),
        );
        act(
            i18n::t(i18n::MAC_SHELL_ADD_LABELS),
            "L",
            PaletteCmd::Pick(PickerKind::Label),
        );
        act(
            i18n::t(i18n::MAC_SHELL_SET_PROJECT),
            "",
            PaletteCmd::Pick(PickerKind::Project),
        );
        act(
            i18n::t(i18n::MAC_SHELL_SET_CYCLE),
            "",
            PaletteCmd::Pick(PickerKind::Cycle),
        );
        act(
            i18n::t(i18n::MAC_SHELL_SET_MILESTONE),
            "",
            PaletteCmd::Pick(PickerKind::Milestone),
        );
        act(
            i18n::t(i18n::MAC_SHELL_DELEGATE_TO_AGENT),
            "",
            PaletteCmd::Pick(PickerKind::Delegate),
        );
        act(
            i18n::t(i18n::MAC_SHELL_SET_DUE_DATE2),
            "D",
            PaletteCmd::Pick(PickerKind::Due),
        );
        act(
            i18n::t(i18n::MAC_SHELL_SET_ESTIMATE2),
            "E",
            PaletteCmd::Pick(PickerKind::Estimate),
        );
        act(
            i18n::t(i18n::MAC_SHELL_SET_PARENT_ISSUE),
            "",
            PaletteCmd::Pick(PickerKind::Parent),
        );
        act(
            i18n::t(i18n::MAC_SHELL_REMOVE_PARENT_MAKE_TOP_LEVEL),
            "",
            PaletteCmd::Issue(IssueCmd::RemoveParent),
        );
        act(
            i18n::t(i18n::MAC_SHELL_ADD_SUB_ISSUE),
            "⇧C",
            PaletteCmd::Issue(IssueCmd::AddSubIssue),
        );
        act(
            i18n::t(i18n::MAC_SHELL_START_ACODING_AGENT),
            "W O",
            PaletteCmd::Pick(PickerKind::Agent),
        );
        act(
            i18n::t(i18n::MAC_SHELL_ADD_RELATION),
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
                RelKind::BlockedBy => i18n::t(i18n::MAC_SHELL_MARK_AS_BLOCKED_BY),
                RelKind::Blocks => i18n::t(i18n::MAC_SHELL_MARK_AS_BLOCKING),
                RelKind::Related => i18n::t(i18n::MAC_SHELL_ADD_RELATED_ISSUE),
                _ => i18n::t(i18n::MAC_SHELL_MARK_AS_DUPLICATE_OF),
            };
            act(label, "", PaletteCmd::Pick(PickerKind::Relation(k)));
        }
        act(
            i18n::t(i18n::MAC_SHELL_DUPLICATE_ISSUE),
            "⌘⇧D",
            PaletteCmd::Issue(IssueCmd::Duplicate),
        );
        act(
            i18n::t(i18n::MAC_SHELL_MOVE_TO_TEAM),
            "",
            PaletteCmd::Pick(PickerKind::Team),
        );
        act(
            i18n::t(i18n::MAC_SHELL_REMIND_ME2),
            "",
            PaletteCmd::Pick(PickerKind::Reminder),
        );
        act(
            i18n::t(i18n::MAC_SHELL_MAKE_RECURRING2),
            "",
            PaletteCmd::Pick(PickerKind::Recurrence),
        );
        let subscribed = self
            .targets()
            .first()
            .is_some_and(|t| self.is_subscribed(*t));
        act(
            if subscribed {
                i18n::t(i18n::MAC_SHELL_UNSUBSCRIBE_FROM_ISSUE)
            } else {
                i18n::t(i18n::MAC_SHELL_SUBSCRIBE_TO_ISSUE)
            },
            "⇧S",
            PaletteCmd::Issue(IssueCmd::Subscribe),
        );
        act(
            i18n::t(i18n::MAC_SHELL_COPY_ISSUE_ID),
            "⌘⇧C",
            PaletteCmd::Issue(IssueCmd::Copy(CopyField::Id)),
        );
        act(
            i18n::t(i18n::MAC_SHELL_COPY_ISSUE_TITLE),
            "",
            PaletteCmd::Issue(IssueCmd::Copy(CopyField::Title)),
        );
        act(
            i18n::t(i18n::MAC_SHELL_ARCHIVE_ISSUE),
            "E",
            PaletteCmd::Archive,
        );
        act(
            i18n::t(i18n::MAC_SHELL_UNARCHIVE_ISSUE),
            "",
            PaletteCmd::Issue(IssueCmd::Unarchive),
        );
        if deletable {
            act(
                i18n::t(i18n::MAC_SHELL_DELETE_ISSUE2),
                "⌘⌫",
                PaletteCmd::Issue(IssueCmd::Delete),
            );
        }
        act(i18n::t(i18n::MAC_SHELL_UNDO), "⌘Z", PaletteCmd::Undo);
        act(i18n::t(i18n::MAC_SHELL_REDO), "⇧⌘Z", PaletteCmd::Redo);
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_INBOX),
            "G I",
            PaletteCmd::Goto(View::Inbox),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_MY_ISSUES),
            "G M",
            PaletteCmd::Goto(View::MyIssues),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_INITIATIVES),
            "G N",
            PaletteCmd::Goto(View::Initiatives),
        );
        act(
            i18n::t(i18n::MAC_SHELL_NEW_INITIATIVE),
            "",
            PaletteCmd::Initiative(InitiativeCmd::New),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_DOCUMENTS),
            "",
            PaletteCmd::Goto(View::Documents(None)),
        );
        act(
            i18n::t(i18n::MAC_SHELL_NEW_DOCUMENT),
            "",
            PaletteCmd::NewDocument,
        );
        act(
            i18n::t(i18n::MAC_SHELL_COPY_LINK_TO_ANEW_ISSUE),
            "",
            PaletteCmd::CopyNewIssueLink,
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_DRAFTS),
            "",
            PaletteCmd::Goto(View::Drafts),
        );
        act(
            i18n::t(i18n::MAC_SHELL_ASK_THE_AGENT),
            "",
            PaletteCmd::Goto(View::Agent(None)),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_PULSE),
            "",
            PaletteCmd::Goto(View::Pulse),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_DASHBOARDS),
            "",
            PaletteCmd::Goto(View::Dashboards),
        );
        act(
            i18n::t(i18n::MAC_SHELL_CONNECT_AN_AGENT_MCP),
            "",
            PaletteCmd::Goto(View::Settings(crate::data::SettingsPage::Connect)),
        );
        act(
            i18n::t(i18n::MAC_SHELL_AGENT_ACTIONS_AND_APPROVALS),
            "",
            PaletteCmd::Goto(View::Settings(crate::data::SettingsPage::AgentActions)),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_PROJECTS2),
            "G P",
            PaletteCmd::Goto(View::Projects),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_CYCLES2),
            "G C",
            PaletteCmd::Goto(View::Cycles),
        );
        act(
            i18n::t(i18n::MAC_SHELL_GO_TO_VIEWS2),
            "G W",
            PaletteCmd::Goto(View::Views),
        );
        self.page_palette_items(&mut act);
        act(
            i18n::t(i18n::MAC_SHELL_FILTER_ASSIGNED_TO_ME),
            "",
            PaletteCmd::FilterMine,
        );
        act(
            i18n::t(i18n::MAC_SHELL_FILTER_UNASSIGNED),
            "",
            PaletteCmd::FilterUnassigned,
        );
        act(
            i18n::t(i18n::MAC_SHELL_FILTER_OVERDUE),
            "",
            PaletteCmd::FilterOverdue,
        );
        for k in 0..5 {
            act(
                &i18n::fill(
                    i18n::t(i18n::MAC_SHELL_FILTER_STATUS),
                    "status",
                    kind_label(k),
                ),
                "",
                PaletteCmd::FilterKind(k),
            );
        }
        for p in 1..5 {
            act(
                &i18n::fill(
                    i18n::t(i18n::MAC_SHELL_FILTER_PRIORITY),
                    "priority",
                    priority_label(p),
                ),
                "",
                PaletteCmd::FilterPriority(p),
            );
        }
        act(
            i18n::t(i18n::MAC_SHELL_CLEAR_FILTERS),
            "",
            PaletteCmd::ClearFilter,
        );
        act(
            i18n::t(i18n::MAC_SHELL_SAVE_CURRENT_FILTER_AS_VIEW),
            "",
            PaletteCmd::SaveView,
        );
        if self.insights_available() {
            let label = if self.insights.open {
                i18n::t(i18n::MAC_SHELL_HIDE_INSIGHTS)
            } else {
                i18n::t(i18n::MAC_SHELL_SHOW_INSIGHTS_CHARTS_OF_THIS_VIEW)
            };
            act(label, "\u{21e7}\u{2318}I", PaletteCmd::Insights);
        }
        act(
            i18n::t(i18n::MAC_SHELL_ROLL_OVER_UNFINISHED_CYCLE_ISSUES),
            "",
            PaletteCmd::RollOverCycles,
        );
        self.transfer_palette_items(&mut act);
        self.nav_palette_items(&mut act);
        act(
            i18n::t(i18n::MAC_SHELL_TOGGLE_LIGHT_DARK_THEME),
            "⇧⌘L",
            PaletteCmd::ToggleTheme,
        );
        act(
            i18n::t(i18n::MAC_SHELL_TOGGLE_DEBUG_PANEL),
            "⌃⇧D",
            PaletteCmd::ToggleDebug,
        );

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
