//! Initiative screens state: the list tab, the keyboard cursor, the open menu and the fields of
//! the create / edit and status update dialogs.
//!
//! Owns: `InitiativesUi`, `InitTab`, `InitGroup`, `InitMenu`, `InitDlg`.
//! Entry points: `InitiativesUi::new`.
//! Not allowed: rendering (no `div()` here).
use super::*;
use crate::i18n;
use gpui::{AppContext as _, Entity, ScrollHandle, Subscription};
use std::collections::BTreeSet;
use ui::{TextInput, TextInputEvent};

/// Status tabs of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InitTab {
    All,
    Active,
    Planned,
    Completed,
}

impl InitTab {
    pub(crate) const ALL: [InitTab; 4] = [
        InitTab::All,
        InitTab::Active,
        InitTab::Planned,
        InitTab::Completed,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            InitTab::All => i18n::t(i18n::MAC_INITIATIVES_ALL_INITIATIVES),
            InitTab::Active => i18n::t(i18n::MAC_INITIATIVES_ACTIVE),
            InitTab::Planned => i18n::t(i18n::MAC_INITIATIVES_PLANNED),
            InitTab::Completed => i18n::t(i18n::MAC_INITIATIVES_COMPLETED_TAB),
        }
    }

    /// Element and probe id of the tab.
    pub(crate) fn key(self) -> &'static str {
        match self {
            InitTab::All => "init-tab-all",
            InitTab::Active => "init-tab-active",
            InitTab::Planned => "init-tab-planned",
            InitTab::Completed => "init-tab-completed",
        }
    }

    /// Whether an initiative of `status` is listed under the tab.
    pub(crate) fn shows(self, status: i64) -> bool {
        match self {
            InitTab::All => true,
            InitTab::Active => status == model::INITIATIVE_ACTIVE,
            InitTab::Planned => status == model::INITIATIVE_PLANNED,
            InitTab::Completed => status == model::INITIATIVE_COMPLETED,
        }
    }
}

/// What the list groups by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InitGroup {
    Status,
    Priority,
    Label,
    /// One outline of everything.
    Nothing,
}

impl InitGroup {
    pub(super) const ALL: [InitGroup; 4] = [
        InitGroup::Status,
        InitGroup::Priority,
        InitGroup::Label,
        InitGroup::Nothing,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            InitGroup::Status => i18n::t(i18n::MAC_INITIATIVES_STATUS),
            InitGroup::Priority => i18n::t(i18n::MAC_INITIATIVES_PRIORITY),
            InitGroup::Label => i18n::t(i18n::MAC_INITIATIVES_LABEL),
            InitGroup::Nothing => i18n::t(i18n::MAC_INITIATIVES_NO_GROUPING),
        }
    }
}

/// The open menu of the initiative pages.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum InitMenu {
    /// Status of an initiative, under its chip.
    Status(Uuid),
    /// Owner of an initiative, under its chip.
    Owner(Uuid),
    /// Add or remove the projects of an initiative.
    Projects(Uuid),
    /// The `...` menu of an initiative page.
    More(Uuid),
    /// Context menu of a list row, at a point.
    Row(Uuid, f32, f32),
    /// Owner of the initiative being written in the dialog.
    FormOwner,
    /// Priority of an initiative, under its chip.
    Priority(Uuid),
    /// Labels of an initiative, under its chip.
    Labels(Uuid),
    /// What an initiative sits under, under its chip.
    Parent(Uuid),
    /// Add or remove the sub-initiatives of one.
    Subs(Uuid),
    /// Grouping of the list.
    Display,
    /// Conditions of the list.
    Filter,
}

/// What the initiative dialog does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InitDlg {
    /// Create (`None`) or edit an initiative.
    Edit(Option<Uuid>),
    /// Post a status update.
    Update(Uuid),
}

/// State of the initiative screens (lives in `Tracklet::init_ui`).
pub struct InitiativesUi {
    pub(crate) tab: InitTab,
    /// Row under the keyboard cursor: an initiative on the list, a project on a page.
    pub(crate) cursor: Option<Uuid>,
    pub(crate) menu: Option<InitMenu>,
    /// Scroll of the list and of the page showing (they follow the cursor).
    pub(crate) scroll: ScrollHandle,
    /// The cursor moved by key: scroll it into view at the next render.
    pub(crate) reveal: bool,
    pub(crate) status: i64,
    pub(crate) owner: Option<Uuid>,
    /// The initiative the one being created goes under.
    pub(crate) parent: Option<Uuid>,
    pub(crate) color: String,
    pub(crate) group_by: InitGroup,
    /// Conditions of the list: any value of a set matches, and every non-empty set applies.
    pub(crate) status_filter: BTreeSet<i64>,
    pub(crate) priority_filter: BTreeSet<i64>,
    pub(crate) label_filter: BTreeSet<Uuid>,
    /// Health chosen in the update dialog (0 on track, 1 at risk, 2 off track).
    pub(crate) health: i64,
    pub(crate) error: Option<String>,
    pub(crate) name: Entity<TextInput>,
    pub(crate) summary: Entity<TextInput>,
    pub(crate) description: Entity<TextInput>,
    pub(crate) target: Entity<TextInput>,
    pub(crate) body: Entity<TextInput>,
    /// Focus of the inputs above, in that order (set once per frame while the dialog shows).
    pub(crate) focused: [bool; 5],
    _subs: Vec<Subscription>,
}

impl InitiativesUi {
    /// Build the state and its text-input subscriptions.
    pub fn new(cx: &mut Context<Tracklet>) -> InitiativesUi {
        let mk = |cx: &mut Context<Tracklet>, ph: &'static str, multiline: bool| {
            cx.new(|cx| TextInput::new(cx, ph, multiline))
        };
        let name = mk(cx, i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_NAME), false);
        let summary = mk(cx, i18n::t(i18n::MAC_INITIATIVES_ADD_ASHORT_SUMMARY), false);
        let description = mk(cx, i18n::t(i18n::MAC_INITIATIVES_WHY_IT_MATTERS), true);
        let target = mk(cx, i18n::t(i18n::MAC_INITIATIVES_YYYY_MM_DD), false);
        let body = mk(cx, i18n::t(i18n::MAC_INITIATIVES_SINCE_LAST), true);
        let subs = [&name, &summary, &description, &target, &body]
            .map(|inp| {
                cx.subscribe(
                    inp,
                    |this: &mut Tracklet, _, ev: &TextInputEvent, cx| match ev {
                        TextInputEvent::Submit => this.submit_project_dialog(cx),
                        TextInputEvent::Cancel => this.close_project_dialog(cx),
                        TextInputEvent::Changed { .. } => cx.notify(),
                        _ => {}
                    },
                )
            })
            .into();
        InitiativesUi {
            tab: InitTab::All,
            cursor: None,
            menu: None,
            scroll: ScrollHandle::new(),
            reveal: false,
            status: model::INITIATIVE_PLANNED,
            owner: None,
            parent: None,
            color: String::new(),
            group_by: InitGroup::Status,
            status_filter: BTreeSet::new(),
            priority_filter: BTreeSet::new(),
            label_filter: BTreeSet::new(),
            health: 0,
            error: None,
            name,
            summary,
            description,
            target,
            body,
            focused: [false; 5],
            _subs: subs,
        }
    }

    /// The dialog's text inputs.
    pub(crate) fn inputs(&self) -> [&Entity<TextInput>; 5] {
        [
            &self.name,
            &self.summary,
            &self.description,
            &self.target,
            &self.body,
        ]
    }
}
