//! Switching between siblings: the "go to" dropdown (project, initiative, cycle, saved view) of
//! the breadcrumb
//! and previous / next (`⌥↑` / `⌥↓`).
//! Owns: `impl Tracklet` methods `switch_target`, `switch_siblings`, `open_switcher`,
//! `apply_switch`, `step_sibling`. The dropdown itself is the property picker
//! (`PickerKind::GoTo`), so search and keyboard behave like every other picker.
//! Not allowed: rendering.
use crate::app::{GoKind, Opt, Overlay, Picker, PickerKind, Tracklet, focus_input};
use crate::data::{View, fmt_day};
use crate::i18n;
use gpui::{AppContext as _, Context, Window};
use model::Value;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;

impl Tracklet {
    /// What the page showing can be switched between (`None`: it has no siblings).
    pub(crate) fn switch_target(&self) -> Option<GoKind> {
        match self.view {
            View::Project(_) => Some(GoKind::Project),
            View::Initiative(_) => Some(GoKind::Initiative),
            View::Cycle(_) => Some(GoKind::Cycle),
            View::Saved(_) => Some(GoKind::View),
            _ => None,
        }
    }

    /// The pages of one kind the dropdown offers, in the order previous / next walks them, as
    /// `(page, name, colour)`. Projects stay within the team they were browsed from; cycles
    /// within the team of the cycle showing (or the current team).
    pub(crate) fn switch_siblings(&self, kind: GoKind) -> Vec<(View, String, Option<gpui::Hsla>)> {
        let l = &self.lookup;
        match kind {
            GoKind::Initiative => self
                .initiative_rows()
                .into_iter()
                .map(|i| (View::Initiative(i.id), i.name, Some(i.color)))
                .collect(),
            GoKind::Project => {
                let scope = self.nav.projects_scope;
                let from = match self.view {
                    View::Project(p) => self.project_path(p),
                    _ => None,
                };
                let within = from.map(|i| self.initiative_project_ids(i));
                // The order of the projects list: by status group, then as stored.
                let mut rows = self.project_rows();
                rows.retain(|r| scope.is_none_or(|t| self.project_in_team(r.id, t)));
                rows.retain(|r| within.as_ref().is_none_or(|w| w.contains(&r.id)));
                rows.sort_by_key(|r| crate::screens::projects::status_rank(r.state));
                rows.into_iter()
                    .map(|r| (View::Project(r.id), r.name, Some(r.color)))
                    .collect()
            }
            GoKind::Cycle => {
                let team = match self.view {
                    View::Cycle(c) => l.cycles.iter().find(|x| x.id == c).map(|x| x.team),
                    _ => self.current_team(),
                };
                let mut cycles: Vec<_> =
                    l.listed_cycles().filter(|c| Some(c.team) == team).collect();
                cycles.sort_by_key(|c| (c.starts, c.id));
                cycles
                    .into_iter()
                    .map(|c| {
                        let name =
                            format!("{} · {} – {}", c.name, fmt_day(c.starts), fmt_day(c.ends));
                        (View::Cycle(c.id), name, None)
                    })
                    .collect()
            }
            GoKind::View => self
                .views_in_order()
                .into_iter()
                .map(|v| (View::Saved(v.id), v.name, None))
                .collect(),
        }
    }

    /// Open the dropdown listing the pages of `kind`, the one showing highlighted.
    pub(crate) fn open_switcher(
        &mut self,
        kind: GoKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pages = self.switch_siblings(kind);
        let all: Vec<Opt> = pages
            .iter()
            .map(|(v, name, color)| Opt {
                label: name.clone(),
                value: page_id(v).map_or(Value::Null, Value::Id),
                kind: if color.is_some() { -4 } else { -8 },
                color: *color,
                active: *v == self.view,
                toggle: None,
            })
            .collect();
        let placeholder = match kind {
            GoKind::Project => i18n::t(i18n::MAC_APP_GO_TO_PROJECT),
            GoKind::Cycle => i18n::t(i18n::MAC_APP_GO_TO_CYCLE),
            GoKind::View => i18n::t(i18n::MAC_APP_GO_TO_VIEW),
            GoKind::Initiative => i18n::t(i18n::MAC_APP_GO_TO_INITIATIVE),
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
        self.picker = Some(Picker {
            kind: PickerKind::GoTo(kind),
            targets: vec![],
            input,
            shown: all.clone(),
            sel: all.iter().position(|o| o.active).unwrap_or(0),
            all,
            for_create: false,
            in_palette: false,
            anchor: None,
            date: None,
            query: String::new(),
            _sub: sub,
        });
        self.overlay = Overlay::Picker;
        cx.notify();
    }

    /// Go to the page picked in the dropdown.
    pub(in crate::app) fn apply_switch(
        &mut self,
        kind: GoKind,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay(window, cx);
        let to = match kind {
            GoKind::Project => View::Project(id),
            GoKind::Cycle => View::Cycle(id),
            GoKind::View => View::Saved(id),
            GoKind::Initiative => View::Initiative(id),
        };
        self.go_to_sibling(to, window, cx);
    }

    /// `⌥↑` / `⌥↓`: the previous or next issue of an open issue, else the previous or next
    /// project, cycle, saved view or team (wrapping around).
    pub fn step_sibling(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.detail.is_some() {
            self.select_delta(delta, cx);
            if let Some(id) = self.current_id() {
                self.open_detail(id, window, cx);
            }
            return;
        }
        let pages: Vec<View> = match (self.switch_target(), self.view.team()) {
            (Some(kind), _) => self
                .switch_siblings(kind)
                .into_iter()
                .map(|p| p.0)
                .collect(),
            (None, Some(_)) => self
                .lookup
                .teams
                .iter()
                .map(|t| self.same_page_of_team(t.id))
                .collect(),
            _ => return,
        };
        let here = self.view.team().map_or(self.view.clone(), |t| {
            // A team page compares by team: its layout may differ from the remembered one.
            self.same_page_of_team(t)
        });
        let Some(at) = pages.iter().position(|v| *v == here) else {
            return;
        };
        let n = pages.len() as isize;
        let to = pages[(at as isize + delta).rem_euclid(n) as usize].clone();
        if to != here {
            self.go_to_sibling(to, window, cx);
        }
    }

    /// The page of `team` matching the team page showing (issues stay issues, projects stay
    /// projects).
    fn same_page_of_team(&self, team: Uuid) -> View {
        match self.view {
            View::TeamProjects(_) => View::TeamProjects(team),
            View::TeamCycles(_) => View::TeamCycles(team),
            View::TeamViews(_) => View::TeamViews(team),
            _ => self.team_issues_view(team),
        }
    }

    /// Show a sibling page, keeping the project tab so projects can be compared tab by tab.
    fn go_to_sibling(&mut self, to: View, window: &mut Window, cx: &mut Context<Self>) {
        self.proj.menu = None;
        self.proj.pd_menu = None;
        if to != self.view {
            self.set_view(to, window, cx);
        }
    }
}

/// The entity a switchable page shows.
fn page_id(v: &View) -> Option<Uuid> {
    match v {
        View::Project(id) | View::Initiative(id) | View::Cycle(id) | View::Saved(id) => Some(*id),
        _ => None,
    }
}
