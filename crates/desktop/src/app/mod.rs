//! The application entity `Tracklet`: root state plus its mutations. Rendering lives in `screens/`.
//! Owns: the `Tracklet` struct and constructor; `state/` (plain types), `actions/` (impl blocks),
//! `actions_defs` (gpui actions). Everything is re-exported flat for `crate::app::*`.
//! Entry point: `Tracklet::new`.
mod actions;
mod actions_defs;
mod state;

use crate::i18n;
pub use actions::{Placement, TriageAction, TriageDraft};
pub use actions_defs::*;
pub use state::*;

use crate::data::View;
use crate::data::*;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, ListAlignment, ListState,
    Subscription, Window,
};
use model::*;
use std::collections::BTreeSet;
use std::sync::Arc;
use sync_client::LiveQuery;
use sync_client::runtime::SyncHandle;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;
use web_time::Instant;

/// Root application state (one per window).
pub struct Tracklet {
    pub sync: SyncHandle,
    pub store: crate::platform::StoreHandle,
    pub me: Uuid,
    pub lookup: Arc<Lookup>,
    pub view: View,
    /// Back/forward history, sidebar layout, favourites, workspace switcher.
    pub nav: NavState,
    pub filter: Filter,
    pub query: LiveQuery,
    pub items: Vec<Item>,
    pub issue_pos: Vec<usize>,
    pub issue_count: usize,
    /// Counts changes of the data and of the query, so lists built from them know when they are
    /// out of date.
    pub(crate) data_gen: u64,
    pub cursor: usize,
    pub multi: BTreeSet<Uuid>,
    pub inbox: Vec<Uuid>,
    pub inbox_ui: crate::screens::InboxUi,
    pub board_ui: crate::screens::BoardState,
    /// Collapsed groups, selection anchor and folding rows of the issue lists.
    pub list_ui: crate::screens::ListUi,
    pub my_ui: crate::screens::MyIssuesUi,
    /// Projects / cycles screens (`screens/projects/`).
    pub proj: crate::screens::ProjUi,
    /// Initiative screens (`screens/initiatives/`).
    pub init_ui: crate::screens::InitiativesUi,
    pub dash: crate::screens::DashUi,
    /// The agent screen (`screens/agent/`).
    pub agent: crate::screens::AgentUi,
    pub detail: Option<Detail>,
    /// The open document page.
    pub doc: Option<DocPage>,
    pub overlay: Overlay,
    pub list_state: ListState,
    pub focus: FocusHandle,
    pub palette: Entity<TextInput>,
    pub palette_items: Vec<PaletteItem>,
    /// The start script of the coding agent last opened.
    pub agent_started: Option<std::path::PathBuf>,
    /// The open picker is choosing the original of a duplicate found in triage.
    pub triage_pick: bool,
    /// The triage page lists snoozed issues too.
    pub triage_snoozed_too: bool,
    /// Scroll position of the team archive page.
    pub archive_scroll: gpui::UniformListScrollHandle,
    pub palette_sel: usize,
    /// Scroll positions of the palette's and the picker's lists (they follow the keyboard cursor).
    pub palette_reveal: crate::screens::ListReveal,
    pub picker_reveal: crate::screens::ListReveal,
    pub create: Option<CreateState>,
    /// CSV import: the dialog, a running import and its report.
    pub import: Option<ImportState>,
    pub picker: Option<Picker>,
    pub toasts: Vec<(String, Instant)>,
    /// Toasts (by push time) offering to undo a transaction.
    pub undo_toasts: Vec<(Instant, Uuid)>,
    pub toast_clock: ToastClock,
    /// Deleted / archived rows still fading out of the lists.
    pub exits: crate::screens::ExitState,
    /// Notification ids already considered for native/in-app alerts.
    pub notified: std::collections::HashSet<Uuid>,
    pub debug: bool,
    pub frame_ms: f32,
    pub last_frame: Instant,
    pub status: sync_client::runtime::Status,
    pub first_paint_reported: bool,
    pub started: Instant,
    pub _subs: Vec<Subscription>,
    pub team_pref: Option<Uuid>,
    pub settings: crate::screens::settings::SettingsState,
    /// Filter menus, display options, context menu, peek (`screens/filters/`).
    pub fx: crate::screens::FxState,
    /// Global search page and help side sheet (`screens/search/`, `screens/help/`).
    pub search: crate::screens::SearchUi,
    pub help: crate::screens::HelpUi,
    /// The insights panel beside lists and boards (`screens/insights/`).
    pub insights: crate::screens::InsightsState,
    /// How the main pane arrives when its content changes (`screens/root_view/page_motion.rs`).
    pub page_motion: crate::screens::PageMotion,
    /// The old local subscriptions file was looked at for this workspace connection
    /// (`app/actions/subscribe.rs`).
    pub subs_moved: bool,
}

impl gpui::EventEmitter<AppEvent> for Tracklet {}

impl Focusable for Tracklet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Tracklet {
    pub fn new(
        sync: SyncHandle,
        store: crate::platform::StoreHandle,
        me: Uuid,
        started: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let lookup = Arc::new(sync.read(Lookup::build));
        let palette =
            cx.new(|cx| TextInput::new(cx, i18n::t(i18n::MAC_SHELL_TYPE_COMMAND_OR_SEARCH), false));
        let sub = cx.subscribe_in(
            &palette,
            window,
            |this: &mut Self, _i, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { .. } => this.refresh_palette(cx),
                TextInputEvent::Submit => this.run_palette(window, cx),
                TextInputEvent::Cancel => this.close_overlay(window, cx),
                TextInputEvent::Blur => {}
            },
        );
        let first_team = lookup.teams.first().map(|t| t.id);
        let view = first_team.map_or(View::MyIssues, View::Team);
        let mut me_ = Tracklet {
            sync: sync.clone(),
            store,
            me,
            lookup,
            nav: NavState::new(Route {
                view: view.clone(),
                detail: None,
            }),
            view,
            filter: Filter::default(),
            query: LiveQuery::new(
                ModelKind::Issue,
                |_| false,
                |_, _| std::cmp::Ordering::Equal,
            ),
            items: vec![],
            issue_pos: vec![],
            issue_count: 0,
            data_gen: 0,
            cursor: 0,
            multi: BTreeSet::new(),
            inbox: vec![],
            inbox_ui: Default::default(),
            board_ui: Default::default(),
            list_ui: Default::default(),
            my_ui: Default::default(),
            proj: crate::screens::ProjUi::new(cx),
            init_ui: crate::screens::InitiativesUi::new(cx),
            dash: crate::screens::DashUi::new(cx),
            agent: crate::screens::AgentUi::new(window, cx),
            detail: None,
            doc: None,
            overlay: Overlay::None,
            list_state: ListState::new(0, ListAlignment::Top, gpui::px(600.)),
            // A tab stop: Tab from the header lands back on the list.
            focus: cx.focus_handle().tab_stop(true),
            palette,
            palette_items: vec![],
            agent_started: None,
            triage_pick: false,
            triage_snoozed_too: false,
            archive_scroll: Default::default(),
            palette_sel: 0,
            palette_reveal: Default::default(),
            picker_reveal: Default::default(),
            create: None,
            import: None,
            picker: None,
            toasts: vec![],
            undo_toasts: vec![],
            toast_clock: Default::default(),
            exits: Default::default(),
            notified: Default::default(),
            debug: false,
            frame_ms: 0.0,
            last_frame: Instant::now(),
            status: Default::default(),
            first_paint_reported: false,
            started,
            _subs: vec![sub],
            team_pref: first_team,
            settings: crate::screens::settings::SettingsState::new(window, cx),
            fx: crate::screens::FxState::new(cx),
            search: crate::screens::SearchUi::new(window, cx),
            help: crate::screens::HelpUi::new(window, cx),
            insights: crate::screens::InsightsState::new(cx),
            page_motion: Default::default(),
            subs_moved: false,
        };
        me_.rebuild_query(cx);
        me_
    }
}

/// Focus a text input in the window.
pub fn focus_input(input: &Entity<TextInput>, window: &mut Window, cx: &mut App) {
    let h = input.read(cx).focus_handle(cx);
    window.focus(&h, cx);
}
