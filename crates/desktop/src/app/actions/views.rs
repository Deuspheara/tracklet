//! Saved views: create from the current filter, rename, edit, duplicate, delete, share, and the
//! unsaved-changes flow (`Save changes` / `Revert`) of a saved view page.
//! Owns: `impl Tracklet` methods for this concern. Entry points: `save_view`, `save_view_as`,
//! `update_saved_view`, `saved_views_for_sidebar`, `apply_filter`, `open_saved_view_state`,
//! `chip_clauses` / `edit_chip`; pure helpers `merge_filters`, `ViewScope`.
//! Scope is stored in the existing `View` fields: personal = private to the owner, team =
//! `team_id` set + shared, workspace = shared without team. `View.filter` holds the filter chips
//! and the display options (`data::view_json`); on a view page the chips are a working copy
//! (`FxState::saved`) and ad-hoc filters (`Tracklet::filter`) layer on top.
use crate::app::Tracklet;
use crate::data::*;
use crate::i18n;
use crate::screens::filters::SavedViewState;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

/// The stored filter plus ad-hoc filters layered on top while the view page is open. Both sets must
/// hold, so the merged clauses are the union; a single `any` flag cannot express a mix of an OR
/// group and extra AND clauses, so the larger side decides: with two or more clauses on both sides the
/// merge falls back to "all".
pub fn merge_filters(base: &Filter, extra: &Filter) -> Filter {
    let (b, e) = (base.prepared(), extra.prepared());
    // With groups on either side, keeping each whole under one "and" is exact.
    if !b.groups.is_empty() || !e.groups.is_empty() {
        return match (b.is_empty(), e.is_empty()) {
            (true, _) => e,
            (_, true) => b,
            _ => Filter {
                groups: vec![b, e],
                ..Default::default()
            },
        };
    }
    let any = if b.clauses.len() <= 1 {
        e.any
    } else if e.clauses.len() <= 1 {
        b.any
    } else {
        false
    };
    let mut clauses = b.clauses;
    for c in e.clauses {
        if !clauses.contains(&c) {
            clauses.push(c);
        }
    }
    Filter {
        clauses,
        any,
        ..Default::default()
    }
}

impl Tracklet {
    /// Palette / bar entry: open the "Save as view" dialog for the current filter.
    pub fn save_view(&mut self, cx: &mut Context<Self>) {
        if self.filter.is_empty() {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_ADD_AFILTER_FIRST_THEN_SAVE).into(),
                Instant::now(),
            ));
            cx.notify();
            return;
        }
        self.open_save_view_dialog(None, cx);
    }

    /// Create a view from the current filter.
    pub fn save_view_as(
        &mut self,
        name: String,
        scope: ViewScope,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return None;
        }
        let id = self.sync.with_core(|c| c.new_id());
        let (shared, team) = scope.fields(self.current_team());
        let mut f = self.filter.clone();
        f.migrate();
        let display = DisplayOpts {
            board: self.showing_board(),
            ..self.fx.display
        };
        let v = model::View {
            id,
            owner_id: self.me,
            team_id: team,
            name,
            filter: view_json(&f, &display),
            shared,
        };
        self.mutate(
            vec![Op::Insert {
                model: ModelKind::View,
                id,
                fields: v.to_fields(),
            }],
            cx,
        );
        Some(id)
    }

    /// Rename / re-scope a saved view.
    pub fn update_saved_view(
        &mut self,
        id: Uuid,
        name: String,
        scope: ViewScope,
        cx: &mut Context<Self>,
    ) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let (shared, team) = scope.fields(self.current_team());
        let mut f = Fields::new();
        f.insert("name".into(), Value::Str(name));
        f.insert("shared".into(), Value::Bool(shared));
        // Keep the team when the scope stays "team"; otherwise follow the scope.
        let team = if scope == ViewScope::Team {
            self.sync
                .read(|c| {
                    c.pool
                        .get(ModelKind::View, id)
                        .and_then(|r| r.id_field("team_id"))
                })
                .or(team)
        } else {
            team
        };
        f.insert("team_id".into(), team.map_or(Value::Null, Value::Id));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::View,
                id,
                fields: f,
            }],
            cx,
        );
    }

    /// Copy of a saved view owned by me ("<name> copy").
    pub fn duplicate_view(&mut self, id: Uuid, cx: &mut Context<Self>) -> Option<Uuid> {
        let src = self
            .sync
            .read(|c| c.pool.get(ModelKind::View, id).cloned())?;
        let nid = self.sync.with_core(|c| c.new_id());
        let v = model::View {
            id: nid,
            owner_id: self.me,
            team_id: src.id_field("team_id"),
            name: format!("{} copy", src.str("name")),
            filter: src.str("filter").into(),
            shared: false,
        };
        self.mutate(
            vec![Op::Insert {
                model: ModelKind::View,
                id: nid,
                fields: v.to_fields(),
            }],
            cx,
        );
        self.toasts.push((
            i18n::t(i18n::MAC_APP_VIEW_DUPLICATED).into(),
            Instant::now(),
        ));
        Some(nid)
    }

    /// Delete a saved view and leave its page when it is showing.
    pub fn delete_saved_view(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.mutate(
            vec![Op::Delete {
                model: ModelKind::View,
                id,
            }],
            cx,
        );
        self.nav
            .favorites
            .retain(|k, i| !(k == crate::app::FavKind::View && i == id));
        self.nav.dirty = true;
        self.toasts
            .push((i18n::t(i18n::MAC_APP_VIEW_DELETED).into(), Instant::now()));
    }

    /// The stored JSON of view `id` (empty when unknown).
    fn view_raw(&self, id: Uuid) -> String {
        let found = self.lookup.views.iter().find(|v| v.0 == id);
        found.map(|v| v.2.clone()).unwrap_or_default()
    }

    /// Entering a view page: apply its chips and display options. `draft` is the unsaved working
    /// copy remembered from the last visit (empty = none).
    pub(in crate::app) fn open_saved_view_state(&mut self, id: Uuid, draft: &str) {
        self.close_saved_view_state();
        let mut s = SavedViewState::open(id, self.view_raw(id), self.fx.display);
        self.fx.display = s.baseline();
        if !draft.is_empty() {
            s.filter = Filter::from_json(draft).prepared();
            self.fx.display = view_display(draft).unwrap_or(self.fx.display);
        }
        self.fx.saved = Some(s);
    }

    /// Leaving a view page: the other lists get their display options back.
    pub(in crate::app) fn close_saved_view_state(&mut self) {
        if let Some(s) = self.fx.saved.take() {
            self.fx.display = s.outer;
        }
    }

    /// Synced rows changed: follow the stored view where there are no local edits.
    pub(in crate::app) fn refresh_saved_view(&mut self) {
        let Some(id) = self.fx.saved.as_ref().map(|s| s.id) else {
            return;
        };
        let raw = self.view_raw(id);
        if let Some(s) = &mut self.fx.saved
            && !raw.is_empty()
            && s.raw != raw
        {
            self.fx.display = s.adopt(raw, self.fx.display);
        }
    }

    /// The unsaved working copy of the open view, for the route memory (empty = nothing unsaved).
    pub(in crate::app) fn saved_view_draft(&self) -> String {
        match &self.fx.saved {
            Some(s) if s.filter_dirty() || self.fx.display != s.baseline() => {
                view_json(&s.filter, &self.fx.display)
            }
            _ => String::new(),
        }
    }

    /// The display options of ordinary lists (what is persisted), even while a view is showing.
    pub(in crate::app) fn list_display(&self) -> DisplayOpts {
        let shown = self.fx.team_display.map_or(self.fx.display, |t| t.1);
        self.fx.saved.as_ref().map_or(shown, |s| s.outer)
    }

    /// What "Reset" returns to and the Display button's dot compares against.
    pub(crate) fn display_baseline(&self) -> DisplayOpts {
        if let Some(saved) = self.fx.saved.as_ref() {
            return saved.baseline();
        }
        self.display_team()
            .and_then(|t| self.team_default(t))
            .unwrap_or_default()
    }

    /// Is a kanban board on screen (a team board, or a page set to board layout)?
    pub fn showing_board(&self) -> bool {
        match self.view {
            crate::data::View::Board(_) => true,
            crate::data::View::Saved(_) => self.fx.display.board,
            _ => self
                .page_layout_key()
                .is_some_and(|k| self.nav.board_pages.contains(&k)),
        }
    }

    /// Can the page showing be a list or a board?
    pub(crate) fn offers_board(&self) -> bool {
        use crate::data::View;
        matches!(self.view, View::Board(_) | View::Team(_) | View::Saved(_))
            || self.page_layout_key().is_some()
    }

    /// Under which name a page that is neither a team's nor a saved view remembers its layout:
    /// My issues (not its activity), a project's issues, a cycle.
    pub(crate) fn page_layout_key(&self) -> Option<String> {
        use crate::data::View;
        match self.view {
            View::MyIssues if self.my_ui.tab != crate::screens::MyTab::Activity => {
                Some("my-issues".into())
            }
            View::Project(p) if self.proj.tab == crate::screens::projects::DetailTab::Issues => {
                Some(format!("project:{p}"))
            }
            View::Cycle(c) => Some(format!("cycle:{c}")),
            _ => None,
        }
    }

    /// My issues' Created and Subscribed: one list, newest first, with nothing to group by.
    pub(crate) fn flat_list(&self) -> bool {
        self.view == crate::data::View::MyIssues && self.my_ui.tab.flat()
    }

    /// The saved view's own filter chips (empty elsewhere). Chip `i` of the filter bar indexes
    /// these first, then the ad-hoc clauses.
    pub(crate) fn view_clauses(&self) -> Vec<Clause> {
        let saved = self.fx.saved.as_ref();
        saved
            .map(|s| s.filter.flat().into_iter().map(|(_, c)| c).collect())
            .unwrap_or_default()
    }

    /// Every chip of the filter bar, in index order.
    pub(crate) fn chip_clauses(&self) -> Vec<Clause> {
        let mut v = self.view_clauses();
        v.extend(self.filter.flat().into_iter().map(|(_, c)| c));
        v
    }

    /// Edit the clause list that holds chip `i`; `f` gets that list and the chip's index in it.
    pub(crate) fn edit_chip(
        &mut self,
        i: usize,
        f: impl FnOnce(&mut Vec<Clause>, usize),
        cx: &mut Context<Self>,
    ) {
        let n = self.view_clauses().len();
        match &mut self.fx.saved {
            Some(s) if i < n => {
                if let Some((list, at)) = s.filter.list_of(i) {
                    f(list, at);
                }
                s.filter.prune();
                self.apply_filter_change(cx);
            }
            _ => self.edit_filter(
                |flt| {
                    if let Some((list, at)) = flt.list_of(i - n) {
                        f(list, at);
                    }
                },
                cx,
            ),
        }
    }

    /// Switch the saved view's own chips between "match all" and "match any".
    pub(crate) fn toggle_view_match(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = &mut self.fx.saved {
            s.filter.any = !s.filter.any;
            self.apply_filter_change(cx);
        }
    }

    /// Does the open saved view differ from what is stored (chips, extra filters or display)?
    pub fn view_has_unsaved(&self) -> bool {
        matches!(self.view, crate::data::View::Saved(_))
            && (!self.filter.is_empty() || !self.saved_view_draft().is_empty())
    }

    /// May I overwrite view `id`? Its owner and workspace admins may (the server enforces it).
    pub(crate) fn can_edit_view(&self, id: Uuid) -> bool {
        let owner = self.sync.read(|c| {
            c.pool
                .get(ModelKind::View, id)
                .and_then(|r| r.id_field("owner_id"))
        });
        owner == Some(self.me) || self.settings_my_role() >= ROLE_ADMIN
    }

    /// `Save changes`: store the edited chips, the extra filters and the display options.
    pub fn save_view_changes(&mut self, cx: &mut Context<Self>) {
        let display = self.fx.display;
        let Some(s) = &mut self.fx.saved else {
            return;
        };
        let id = s.id;
        let json = view_json(&merge_filters(&s.filter, &self.filter), &display);
        *s = SavedViewState::open(id, json.clone(), s.outer);
        self.filter = Filter::default();
        let mut f = Fields::new();
        f.insert("filter".into(), Value::Str(json));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::View,
                id,
                fields: f,
            }],
            cx,
        );
        self.rebuild_query(cx);
        self.toasts
            .push((i18n::t(i18n::MAC_APP_VIEW_SAVED).into(), Instant::now()));
        cx.notify();
    }

    /// `Revert`: back to the stored chips and display options, without the extra filters.
    pub fn revert_view_changes(&mut self, cx: &mut Context<Self>) {
        self.filter = Filter::default();
        if let Some(s) = &mut self.fx.saved {
            s.filter = s.stored.clone();
            self.fx.display = s.baseline();
        }
        self.cursor = 0;
        self.rebuild_query(cx);
        cx.notify();
    }

    /// The team a saved view belongs to (`None`: personal or workspace).
    pub(crate) fn view_team(&self, id: Uuid) -> Option<Uuid> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::View, id)
                .and_then(|r| r.id_field("team_id"))
        })
    }

    /// Saved views in the order every list shows them: workspace, team, personal; by name.
    pub(crate) fn views_in_order(&self) -> Vec<SidebarView> {
        let mut v = self.saved_views_for_sidebar();
        v.sort_by_key(|v| v.scope.rank());
        v
    }

    /// Saved views visible to me, for the sidebar section: mine plus the shared ones, by name.
    pub fn saved_views_for_sidebar(&self) -> Vec<SidebarView> {
        let me = self.me;
        let mut v: Vec<SidebarView> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::View)
                .map(|r| {
                    let shared = matches!(r.get("shared"), Some(Value::Bool(true)));
                    SidebarView {
                        id: r.id,
                        name: r.str("name").into(),
                        scope: ViewScope::of(shared, r.id_field("team_id")),
                        mine: r.id_field("owner_id") == Some(me),
                    }
                })
                .filter(|v| v.mine || v.scope != ViewScope::Personal)
                .collect()
        });
        v.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        v
    }

    pub fn apply_filter(&mut self, f: impl FnOnce(&mut Filter, Uuid), cx: &mut Context<Self>) {
        let me = self.me;
        f(&mut self.filter, me);
        self.cursor = 0;
        self.rebuild_query(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clause(k: i64) -> Clause {
        Clause::new(FilterField::Status, vec![Val::Int(k)])
    }

    #[test]
    fn scope_roundtrips_through_view_fields() {
        let team = Uuid::from_u128(7);
        for s in [ViewScope::Personal, ViewScope::Team, ViewScope::Workspace] {
            let (shared, t) = s.fields(Some(team));
            assert_eq!(ViewScope::of(shared, t), s);
        }
    }

    #[test]
    fn merge_unions_clauses_without_duplicates() {
        let base = Filter {
            clauses: vec![clause(1)],
            ..Default::default()
        };
        let extra = Filter {
            clauses: vec![clause(1), clause(2)],
            ..Default::default()
        };
        let m = merge_filters(&base, &extra);
        assert_eq!(m.clauses, vec![clause(1), clause(2)]);
        assert!(!m.any);
    }

    #[test]
    fn merge_keeps_or_of_the_larger_side() {
        let or_base = Filter {
            clauses: vec![clause(1), clause(2)],
            any: true,
            ..Default::default()
        };
        let one = Filter {
            clauses: vec![clause(3)],
            ..Default::default()
        };
        assert!(merge_filters(&or_base, &one).any);
        let two = Filter {
            clauses: vec![clause(3), clause(4)],
            ..Default::default()
        };
        assert!(!merge_filters(&or_base, &two).any);
    }
}
