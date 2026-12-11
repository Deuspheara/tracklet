//! Projects screen state: view mode, zoom, menus, dialog kind and the `ProjUi` struct.
//! Owns: `ProjUi`, `ProjMode`, `Zoom`, `ProjMenu`, `DetailTab`, `Dlg`, `PRow` and the project status table.
//! Entry points: `ProjUi::new`.
//! Not allowed: rendering (no `div()` here).
use super::*;
use crate::i18n;

/// List (default) or timeline (the roadmap capture).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjMode {
    List,
    Timeline,
}

/// Timeline zoom level.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zoom {
    Week,
    Month,
    Quarter,
    Year,
}

/// Open popover of the projects header.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjMenu {
    Zoom,
    Display,
    Filter,
}

/// Inline property menus of the project overview.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PdMenu {
    Status,
    Lead,
    Members,
    Teams,
    Initiatives,
    Priority,
    Labels,
    BlockedBy,
    Blocking,
}

/// Detail page tabs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetailTab {
    Overview,
    Issues,
    Milestones,
}

/// Which dialog the projects / cycles screens show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dlg {
    Project(Option<Uuid>),
    Cycle(Option<Uuid>),
    /// Roll the incomplete issues of this cycle over to the next one.
    Rollover(Uuid),
    /// Create / edit a milestone: `(project, milestone)`.
    Milestone(Uuid, Option<Uuid>),
    /// Post a status update on a project.
    Update(Uuid),
    /// Per-team cycle automation settings.
    CycleRule(Uuid),
    /// Save the current filters as a view (`None`) or edit a saved view.
    SaveView(Option<Uuid>),
    /// Multi-pick open issues to add to this cycle.
    AddToCycle(Uuid),
    /// Create / edit an initiative or post its update (`screens/initiatives/`).
    Initiative(crate::screens::InitDlg),
    /// Confirm leaving (or snoozing in) triage, with an optional comment.
    Triage(crate::app::TriageAction),
    /// What one version of an issue's description changed; `deleting` asks to confirm its
    /// delete (admins).
    DescriptionVersion {
        issue: Uuid,
        version: Uuid,
        deleting: bool,
    },
}

/// View state of the projects / cycles screens (lives in `Tracklet::proj`).
pub struct ProjUi {
    pub mode: ProjMode,
    pub zoom: Zoom,
    /// Horizontal timeline pan in logical px (0 = today at its default x).
    pub pan: f32,
    pub menu: Option<ProjMenu>,
    pub tab: DetailTab,
    pub panel: bool,
    pub status_filter: BTreeSet<i64>,
    pub priority_filter: BTreeSet<i64>,
    pub label_filter: BTreeSet<Uuid>,
    pub dep_filter: BTreeSet<DepFilter>,
    pub group_by: ProjGroup,
    pub order_by: ProjOrder,
    /// List archived projects too.
    pub show_archived: bool,
    /// Inline property menu open on the project overview.
    pub pd_menu: Option<PdMenu>,
    /// Timeline bar being dragged.
    pub tl_drag: Option<super::TlDrag>,
    pub cycle_menu: Option<Uuid>,
    pub collapsed: BTreeSet<&'static str>,
    pub dlg: Option<Dlg>,
    pub error: Option<String>,
    pub p_color: String,
    /// Symbol picked in the project dialog; `None` keeps the server default.
    pub p_icon: Option<&'static str>,
    pub p_state: i64,
    pub p_lead: Option<Uuid>,
    /// Health chosen in the project-update dialog (0 on track, 1 at risk, 2 off track).
    pub u_health: i64,
    /// Scope chosen in the save-view dialog.
    pub v_scope: crate::data::ViewScope,
    /// Focus the name input on the next dialog render (set by callers without a window).
    pub focus_pending: bool,
    /// Issues ticked in the add-to-cycle picker.
    pub add_sel: BTreeSet<Uuid>,
    pub c_team: Uuid,
    pub c_weeks: i64,
    /// Cycle automation dialog fields.
    pub r_auto: bool,
    pub r_cooldown: i64,
    pub r_rollover: bool,
    /// Day the cycle automation last ran in this session.
    pub cycle_job_day: Option<i64>,
    pub name: Entity<TextInput>,
    /// The optional comment of the triage dialog, and what that dialog is about.
    pub note: Entity<TextInput>,
    pub triage: crate::app::TriageDraft,
    pub summary: Entity<TextInput>,
    pub start: Entity<TextInput>,
    pub target: Entity<TextInput>,
    pub focused: [bool; 4],
    pub _subs: Vec<Subscription>,
}

impl ProjUi {
    /// Build the state and its text-input subscriptions.
    pub fn new(cx: &mut Context<Tracklet>) -> ProjUi {
        let mk = |cx: &mut Context<Tracklet>, ph: &'static str| {
            cx.new(|cx| TextInput::new(cx, ph, false))
        };
        let name = mk(cx, i18n::t(i18n::MAC_PROJECTS_PROJECT_NAME));
        let note = mk(cx, i18n::t(i18n::MAC_PROJECTS_ADD_ACOMMENT_OPTIONAL));
        let summary = mk(cx, i18n::t(i18n::MAC_PROJECTS_ADD_ASHORT_SUMMARY));
        let start = mk(cx, i18n::t(i18n::MAC_PROJECTS_YYYY_MM_DD));
        let target = mk(cx, i18n::t(i18n::MAC_PROJECTS_YYYY_MM_DD));
        let mut subs = vec![];
        for inp in [&name, &summary, &start, &target, &note] {
            subs.push(cx.subscribe(
                inp,
                |this: &mut Tracklet, _, ev: &TextInputEvent, cx| match ev {
                    TextInputEvent::Submit => this.submit_project_dialog(cx),
                    TextInputEvent::Cancel => this.close_project_dialog(cx),
                    TextInputEvent::Changed { .. } => cx.notify(),
                    _ => {}
                },
            ));
        }
        // Daily cycle automation: checked every few minutes, runs at most once per day.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(300))
                    .await;
                if this.update(cx, |t, cx| t.maybe_run_cycle_job(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        ProjUi {
            mode: ProjMode::List,
            zoom: Zoom::Year,
            pan: 0.,
            menu: None,
            tab: DetailTab::Overview,
            panel: true,
            status_filter: BTreeSet::new(),
            priority_filter: BTreeSet::new(),
            label_filter: BTreeSet::new(),
            dep_filter: BTreeSet::new(),
            group_by: ProjGroup::Status,
            order_by: ProjOrder::Name,
            show_archived: false,
            pd_menu: None,
            tl_drag: None,
            cycle_menu: None,
            collapsed: BTreeSet::new(),
            dlg: None,
            error: None,
            p_color: hex_string(COLOR_CHOICES[6]),
            p_icon: None,
            p_state: 0,
            p_lead: None,
            u_health: 0,
            v_scope: crate::data::ViewScope::Personal,
            focus_pending: false,
            add_sel: BTreeSet::new(),
            c_team: Uuid::nil(),
            c_weeks: 2,
            r_auto: true,
            r_cooldown: 0,
            r_rollover: true,
            cycle_job_day: None,
            name,
            note,
            triage: Default::default(),
            summary,
            start,
            target,
            focused: [false; 4],
            _subs: subs,
        }
    }
}

// --------------------------------------------------------------------------- data
/// Display name, status glyph kind (0 backlog .. 4 canceled) of a project `state` value.
/// 0 Planned, 1 In progress, 2 Completed (seed values), 3 Canceled, 4 Backlog.
pub(crate) fn pstatus(state: i64) -> (&'static str, i64) {
    match state {
        0 => (i18n::t(i18n::MAC_PROJECTS_PLANNED), 1),
        1 => (i18n::t(i18n::MAC_PROJECTS_IN_PROGRESS), 2),
        2 => (i18n::t(i18n::MAC_PROJECTS_COMPLETED), 3),
        3 => (i18n::t(i18n::MAC_PROJECTS_CANCELED), 4),
        _ => (i18n::t(i18n::MAC_PROJECTS_BACKLOG), 0),
    }
}

/// Order of the status groups in the list.
pub(crate) const PSTATE_ORDER: [i64; 5] = [4, 0, 1, 2, 3];

/// Position of a status group in the list (unknown states last).
pub(crate) fn status_rank(state: i64) -> usize {
    PSTATE_ORDER
        .iter()
        .position(|s| *s == state)
        .unwrap_or(PSTATE_ORDER.len())
}

/// Project summary row (progress, dates, lead) shared by list, timeline and detail.
#[derive(Clone)]
pub(crate) struct PRow {
    pub id: Uuid,
    pub name: String,
    pub color: Hsla,
    pub icon: &'static str,
    pub summary: String,
    pub state: i64,
    pub lead: Option<(Uuid, String)>,
    pub start: Option<i64>,
    pub target: Option<i64>,
    pub done: usize,
    pub started: usize,
    pub total: usize,
    pub health: Option<Health>,
    /// The project's own priority (0 = none, then urgent to low).
    pub priority: i64,
    /// Its workspace labels.
    pub labels: Vec<Uuid>,
    /// The projects it waits on, and those waiting on it.
    pub blockers: Vec<Uuid>,
    pub blocking: Vec<Uuid>,
    /// It starts before one of its blockers is meant to finish.
    pub violated: bool,
    /// Archived (only listed with "Show archived"; restorable from its page).
    pub archived: bool,
}

impl PRow {
    /// Completed fraction in `0.0..=1.0`.
    pub fn frac(&self) -> f32 {
        if self.total == 0 {
            0.
        } else {
            self.done as f32 / self.total as f32
        }
    }
}
