//! Maps `--route` / `--state` onto `Tracklet` calls once the offscreen window exists.
//!
//! Owns: `apply_route`, the create-modal prefill, delayed pickers. Entry point: `apply_route`.
//! Depends on: `states` for per-route state helpers.
//! Not allowed: window creation or saving.
use super::Args;
use super::issue_states::issue_state;
use super::qa_states::qa_state;
use super::states::{fx_state, inbox_state, my_issues_state, rich_state};
use crate::app::{PickerKind, Tracklet};
use crate::data::View;
use gpui::Window;

/// Navigate the fresh `Tracklet` to the requested route and apply the requested state.
pub(crate) fn apply_route(
    t: &mut Tracklet,
    args: &Args,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    if super::popover_states::popover_state(t, &args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if super::insights::insights_state(t, &args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if super::import::import_state(t, &args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if super::templates::templates_state(t, &args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if t.dashboard_capture(&args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if t.agent_capture(&args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if t.initiative_capture(&args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if t.settings_capture(
        &args.route,
        &args.fixture,
        args.state.as_deref(),
        window,
        cx,
    ) {
        cx.notify();
        return;
    }
    // Searching documents needs some to find.
    if args.route == "search" && args.state.as_deref() == Some("documents") {
        super::document_states::documents_route(t, "documents", None, window, cx);
    }
    if t.states_capture(&args.route, args.state.as_deref(), window, cx) {
        cx.notify();
        return;
    }
    if let Some(chips) = t.proj_capture(&args.route, args.state.as_deref(), window, cx) {
        if chips {
            fx_state(t, "filter-chips", window, cx);
        }
        match args.state.as_deref() {
            Some(state @ ("board" | "board-shut")) => show_board(t, state, window, cx),
            Some("crowded") => super::qa_states::crowd_filters(t, cx),
            _ => {}
        }
        cx.notify();
        return;
    }
    let eng = t.lookup.teams.first().map(|x| x.id);
    match args.route.as_str() {
        "inbox" => t.set_view(View::Inbox, window, cx),
        "my-issues" => {
            t.set_view(View::MyIssues, window, cx);
            if let Some(state @ ("board" | "board-shut")) = args.state.as_deref() {
                show_board(t, state, window, cx);
            }
        }
        route @ ("documents" | "document") => {
            super::document_states::documents_route(t, route, args.state.as_deref(), window, cx)
        }
        "board" => {
            if let Some(e) = eng {
                t.set_view(View::Board(e), window, cx)
            }
        }
        "projects" => t.set_view(View::Projects, window, cx),
        "components" => t.set_view(View::Gallery, window, cx),
        "cycles" => t.set_view(View::Cycles, window, cx),
        "views" => t.set_view(View::Views, window, cx),
        "triage" => {
            if let Some(e) = eng {
                // The team's triage on, with three of its issues waiting.
                t.set_triage_rule(e, |r| r.enabled = true, cx);
                let some: Vec<_> = t.sync.read(|c| {
                    c.pool
                        .by_index(model::ModelKind::Issue, "team_id", e)
                        .map(|r| r.id)
                        .take(3)
                        .collect()
                });
                let ops = some
                    .iter()
                    .map(|&issue| {
                        let row = model::IssueTriage {
                            id: model::issue_triage_id(issue),
                            team_id: e,
                            issue_id: issue,
                            snoozed_until: None,
                        };
                        protocol::Op::Insert {
                            model: model::ModelKind::IssueTriage,
                            id: row.id,
                            fields: model::Entity::to_fields(&row),
                        }
                    })
                    .collect();
                t.mutate(ops, cx);
                t.set_view(View::Triage(e), window, cx);
                if args.state.as_deref() == Some("snooze") {
                    t.begin_triage(crate::app::TriageAction::Snooze, window, cx);
                }
            }
        }
        "archive" => {
            if let Some(e) = eng {
                // Two deleted, two archived and one archived project, as the page lists them.
                let some: Vec<_> = t.sync.read(|c| {
                    c.pool
                        .by_index(model::ModelKind::Issue, "team_id", e)
                        .map(|r| r.id)
                        .take(4)
                        .collect()
                });
                t.delete_issues(&some[..some.len().min(2)], cx);
                t.archive_issues(&some[some.len().min(2)..], false, cx);
                if let Some(p) = t.lookup.projects.last().map(|p| p.id) {
                    t.archive_project(p, window, cx);
                }
                t.toasts.clear();
                t.set_view(View::Archive(e), window, cx);
            }
        }
        "team-projects" => {
            if let Some(e) = eng {
                t.set_view(View::TeamProjects(e), window, cx)
            }
        }
        "team-cycles" => {
            if let Some(e) = eng {
                t.set_view(View::TeamCycles(e), window, cx)
            }
        }
        "team-views" => {
            if let Some(e) = eng {
                t.set_view(View::TeamViews(e), window, cx)
            }
        }
        // The sidebar's "More" menu, open over the team list.
        "nav-more" => t.nav.more_menu = true,
        // The project dropdown of the breadcrumbs, open on a project page.
        "project-switcher" => {
            if let Some(p) = t.lookup.projects.first().map(|p| p.id) {
                t.open_project(p, window, cx);
                t.open_switcher(crate::app::GoKind::Project, window, cx);
            }
        }
        "issue" => {
            let key_team = t
                .lookup
                .teams
                .iter()
                .find(|x| x.key == "ENG" || x.key == "HBR")
                .map(|x| x.id);
            if let Some(e) = key_team {
                t.set_view(View::Team(e), window, cx);
            }
            t.open_detail(uuid::Uuid::from_u128(1000), window, cx)
        }
        "create" => {
            if args.fixture.starts_with("create") {
                // The refs' backdrop is the Active tab with an empty active set.
                t.apply_filter(|f, _| f.kinds = [1, 2].into_iter().collect(), cx);
            }
            t.open_create(None, window, cx)
        }
        "palette" => t.open_palette(window, cx),
        _ => {}
    }
    if let Some(st) = args.state.as_deref() {
        match args.route.as_str() {
            "inbox" => inbox_state(t, st, window, cx),
            "my-issues" => my_issues_state(t, st, cx),
            "issue" if st == "rich" => rich_state(t, cx),
            "issue" => {
                issue_state(t, st, window, cx);
            }
            _ => {}
        }
    }
    match args.state.as_deref() {
        // Pickers resolve their anchor from the previous frame, so they settle by the 2nd frame.
        Some(s) if s.starts_with("create") => {
            prepare_create(t, s, window, cx);
            if let Some(k) = delayed_picker(Some(s)) {
                t.open_picker(k, window, cx);
            }
        }
        Some(s) if delayed_picker(Some(s)).is_some() => {
            if s == "picker-status" {
                t.apply_filter(|f, _| f.kinds = [1, 2].into_iter().collect(), cx);
            }
            if let Some(k) = delayed_picker(Some(s)) {
                t.open_picker(k, window, cx)
            }
        }
        Some("palette-open") => t.open_palette(window, cx),
        Some("onboarding-palette") => {
            cx.set_global(ui::OnboardingMode);
            if let Some(ix) = t
                .query
                .ids()
                .iter()
                .position(|x| *x == uuid::Uuid::from_u128(1101))
            {
                t.cursor = ix;
            }
            t.open_palette(window, cx);
        }
        Some(s) if t.nav_capture(s, cx) => {}
        Some(s) if qa_state(t, s, cx) => {}
        Some(s) if fx_state(t, s, window, cx) => {}
        Some("multi-select") => {
            let ids: Vec<_> = t
                .items
                .iter()
                .filter_map(|i| match i {
                    crate::data::Item::Issue(id) => Some(*id),
                    _ => None,
                })
                .take(3)
                .collect();
            t.multi.extend(ids);
        }
        _ => {}
    }
    cx.notify();
}

/// `create-filled`, `create-props` and `create-picker-<kind>`: the modal as in the refs.
fn prepare_create(
    t: &mut Tracklet,
    state: &str,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    if t.create.is_none() {
        t.open_create(None, window, cx);
    }
    let l = t.lookup.clone();
    let label = l
        .labels
        .values()
        .find(|x| x.name == "Improvement")
        .map(|x| x.id);
    let me2 = l.users.values().filter(|u| !u.is_agent).map(|u| u.id).max();
    let Some(c) = &mut t.create else { return };
    c.title.update(cx, |i, cx| {
        i.set_text("Speed up the first calendar load", cx)
    });
    c.desc.update(cx, |i, cx| {
        i.set_text(
            "Find why the calendar waits on availability and shorten the first load",
            cx,
        )
    });
    if state == "create-close"
        && let Some(c) = &mut t.create
    {
        c.confirm_close = true;
    }
    let Some(c) = &mut t.create else { return };
    if state == "create-repeat" {
        c.repeat = Some((1, 2));
    }
    let props = state == "create-props" || state.starts_with("create-picker");
    if props {
        c.labels = label.into_iter().collect();
        if state != "create-picker-priority" {
            c.priority = 3;
        }
        if !matches!(state, "create-picker-assignee") && state != "create-picker-priority" {
            c.assignee = me2;
        }
    }
}

/// Picker to open once the first frame has been laid out (`--state picker-status` etc.).
fn delayed_picker(state: Option<&str>) -> Option<PickerKind> {
    match state? {
        "picker-status" => Some(PickerKind::Status),
        "picker-assignee" | "create-picker-assignee" => Some(PickerKind::Assignee),
        "picker-priority" | "create-picker-priority" => Some(PickerKind::Priority),
        "picker-label" | "create-picker-label" => Some(PickerKind::Label),
        "create-picker-status" => Some(PickerKind::Status),
        _ => None,
    }
}

/// The page's issues as a board; `board-shut` leaves its empty columns off.
fn show_board(
    t: &mut Tracklet,
    state: &str,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    t.proj.tab = crate::screens::projects::DetailTab::Issues;
    t.set_layout_mode(true, window, cx);
    if state == "board-shut" {
        t.set_display_opts(|d| d.show_empty_columns = false, cx);
    }
}
