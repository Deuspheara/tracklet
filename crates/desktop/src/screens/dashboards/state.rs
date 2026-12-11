//! State of the dashboard pages and of Pulse: the open menu, the name being edited, the charts
//! computed for what is on screen, and the Pulse tab.
//!
//! Owns: `DashUi`, `DashMenu`, `TilePick`, `PulseTab`, `TileData`, `CacheKey`.
//! Entry points: `DashUi::new`.
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::data::insights::{Report, Trend};
use crate::i18n;
use crate::screens::insights::ColourSlots;
use gpui::{AppContext as _, Context, Entity, Subscription};
use std::collections::HashSet;
use std::rc::Rc;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;

/// Which choice of a tile has its menu open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TilePick {
    Kind,
    Scope,
    Measure,
    Slice,
    Segment,
    /// Move and remove.
    More,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DashMenu {
    /// A choice of the tile shown at this place.
    Tile(usize, TilePick),
    /// The `...` menu of the dashboard page.
    Page(Uuid),
}

/// Which updates Pulse lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum PulseTab {
    #[default]
    All,
    Projects,
    Initiatives,
}

impl PulseTab {
    pub(crate) const ALL: [PulseTab; 3] =
        [PulseTab::All, PulseTab::Projects, PulseTab::Initiatives];

    pub(crate) fn label(self) -> &'static str {
        match self {
            PulseTab::All => i18n::t(i18n::MAC_PAGES_ALL_UPDATES),
            PulseTab::Projects => i18n::t(i18n::MAC_PAGES_PROJECTS),
            PulseTab::Initiatives => i18n::t(i18n::MAC_PAGES_INITIATIVES),
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            PulseTab::All => "pulse-tab-all",
            PulseTab::Projects => "pulse-tab-projects",
            PulseTab::Initiatives => "pulse-tab-initiatives",
        }
    }
}

/// What one tile draws.
pub(crate) enum TileData {
    Columns(Report),
    Trend(Trend),
    Number(Report),
}

/// What the computed charts depend on.
#[derive(PartialEq, Eq)]
pub(crate) struct CacheKey {
    pub dashboard: Uuid,
    /// `InsightsState::epoch`: bumped whenever issues may have changed.
    pub epoch: u64,
    pub tiles: String,
    pub today: i64,
}

pub struct DashUi {
    pub(crate) menu: Option<DashMenu>,
    /// The name of the dashboard on screen, editable in place.
    pub(crate) name: Entity<TextInput>,
    /// Whose name the field holds.
    pub(crate) name_of: Option<Uuid>,
    /// The stored name last put in the field: typing is only replaced when this changes.
    pub(crate) name_stored: String,
    pub(crate) cache: Option<(CacheKey, Rc<Vec<TileData>>)>,
    pub(crate) colours: ColourSlots,
    /// Issues whose history was already asked for (charts of durations and completions).
    pub(crate) wanted: HashSet<Uuid>,
    pub(crate) pulse: PulseTab,
    _subs: Vec<Subscription>,
}

impl DashUi {
    pub fn new(cx: &mut Context<Tracklet>) -> DashUi {
        let name =
            cx.new(|cx| TextInput::new(cx, i18n::t(i18n::MAC_DASHBOARDS_DASHBOARD_NAME), false));
        let sub = cx.subscribe(
            &name,
            |this: &mut Tracklet, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit | TextInputEvent::Blur => this.commit_dashboard_name(cx),
                TextInputEvent::Cancel => {
                    this.dash.name_of = None;
                    cx.notify();
                }
                TextInputEvent::Changed { .. } => cx.notify(),
            },
        );
        DashUi {
            menu: None,
            name,
            name_of: None,
            name_stored: String::new(),
            cache: None,
            colours: Default::default(),
            wanted: Default::default(),
            pulse: PulseTab::All,
            _subs: vec![sub],
        }
    }
}
