//! Filter/menu state: `FxState` (lives in `Tracklet::fx`), `Menu`, `MenuKind`, `Sub`, `Drop`,
//! `SavedViewState`.
//!
//! Owns: the transient data of the filter menu, operator/value menus, context menu, display popover and peek,
//! and the working copy of the open saved view.
//! Entry points: [`FxState::new`], [`Menu::new`], [`SavedViewState::open`].
//! Depends on: `crate::view` prelude only. No rendering here.
use super::*;
use gpui::{FocusHandle, Pixels, Point};

/// Everything transient the filter/menu/peek UI needs (lives in `Tracklet::fx`).
pub struct FxState {
    pub focus: FocusHandle,
    pub menu: Option<Menu>,
    /// The group of the page filter that the open filter menu adds to.
    pub group_target: Option<Vec<usize>>,
    pub display: DisplayOpts,
    /// While a team with a default is showing: the team and the other lists' options.
    pub team_display: Option<(Uuid, DisplayOpts)>,
    pub peek: Option<Uuid>,
    /// Issues of the current team that the active filters hide.
    pub hidden: usize,
    /// Set while a saved view page is showing.
    pub saved: Option<SavedViewState>,
    /// Scroll positions of the menu's root and submenu lists.
    pub(crate) reveal: [ListReveal; 2],
    /// Where the pointer last was over a menu row, and the row waiting for it to rest there.
    pub(crate) pointer: Option<Point<Pixels>>,
    pub(crate) aim: Option<gpui::Task<()>>,
}

impl FxState {
    /// Fresh state with no menu open and default display options.
    pub fn new(cx: &mut Context<Tracklet>) -> Self {
        FxState {
            focus: cx.focus_handle(),
            menu: None,
            group_target: None,
            pointer: None,
            aim: None,
            display: DisplayOpts::default(),
            team_display: None,
            peek: None,
            hidden: 0,
            saved: None,
            reveal: Default::default(),
        }
    }
}

/// The open saved view: what is stored, the working copy of its chips, and the list display
/// options to give back on leaving. The working display options live in `FxState::display`.
#[derive(Clone, Debug)]
pub struct SavedViewState {
    pub id: Uuid,
    /// The `View.filter` JSON last seen, to notice changes coming from sync.
    pub raw: String,
    /// The stored filter chips.
    pub stored: Filter,
    /// The chips as edited on this page.
    pub filter: Filter,
    /// The stored display options (`None` for views saved without any).
    pub display: Option<DisplayOpts>,
    /// Display options of the other lists, restored when the view is left.
    pub outer: DisplayOpts,
}

impl SavedViewState {
    /// Open view `id` whose stored JSON is `raw`, over the list display options `outer`.
    pub fn open(id: Uuid, raw: String, outer: DisplayOpts) -> Self {
        let stored = Filter::from_json(&raw).prepared();
        SavedViewState {
            id,
            filter: stored.clone(),
            display: view_display(&raw),
            stored,
            raw,
            outer,
        }
    }

    /// The display options the view opens with; saved views without any follow the list's.
    pub fn baseline(&self) -> DisplayOpts {
        self.display.unwrap_or(self.outer)
    }

    pub fn filter_dirty(&self) -> bool {
        self.filter != self.stored
    }

    /// The stored JSON changed (saved here or elsewhere). Parts without local edits follow it.
    /// Returns the display options that should now show, given the ones showing.
    pub fn adopt(&mut self, raw: String, showing: DisplayOpts) -> DisplayOpts {
        let keep_filter = self.filter_dirty();
        let keep_display = showing != self.baseline();
        let next = SavedViewState::open(self.id, raw, self.outer);
        if !keep_filter {
            self.filter = next.filter;
        }
        self.stored = next.stored;
        self.display = next.display;
        self.raw = next.raw;
        if keep_display {
            showing
        } else {
            self.baseline()
        }
    }
}

/// Which popup the open [`Menu`] is.
#[derive(Clone, PartialEq)]
pub enum MenuKind {
    Filter,
    Operator(usize),
    Value(usize),
    Display,
    Ctx {
        at: Point<Pixels>,
        targets: Vec<Uuid>,
        /// Opens upward (bulk bar).
        up: bool,
    },
    Confirm(Vec<Uuid>),
}

/// Submenu pages.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sub {
    Field(FilterField),
    Status,
    Assign,
    Priority,
    Labels,
    Project,
    Cycle,
    Copy,
}

/// Dropdown open inside the display popover.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Drop {
    Grouping,
    SubGrouping,
    Ordering,
    Completed,
}

/// One open menu: its kind, selection per level, search text and submenu.
#[derive(Clone)]
pub struct Menu {
    pub kind: MenuKind,
    pub sel: [usize; 2],
    /// Level the keyboard drives (0 root, 1 submenu).
    pub level: usize,
    pub sub: Option<Sub>,
    /// Search / type-ahead text per level.
    pub q: [String; 2],
    /// Issue counts of the value list shown at level 1 (aligned with the unfiltered list).
    pub counts: Vec<usize>,
    /// Only the submenu is shown (bulk bar buttons, chip value picker).
    pub solo: bool,
    pub drop: Option<Drop>,
    pub disp_sel: usize,
    pub kbd: bool,
}

impl Menu {
    /// A closed-submenu menu of `kind` with nothing selected.
    pub fn new(kind: MenuKind) -> Menu {
        Menu {
            kind,
            sel: [0, 0],
            level: 0,
            sub: None,
            q: [String::new(), String::new()],
            counts: vec![],
            solo: false,
            drop: None,
            disp_sel: 0,
            kbd: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filtered(priority: i64, display: Option<DisplayOpts>) -> String {
        let f = Filter {
            clauses: vec![Clause::new(FilterField::Priority, vec![Val::Int(priority)])],
            ..Default::default()
        };
        display.map_or_else(|| f.to_json(), |d| view_json(&f, &d))
    }

    #[test]
    fn views_without_display_follow_the_list_and_stored_ones_apply() {
        let outer = DisplayOpts {
            grouping: Grouping::Assignee,
            ..Default::default()
        };
        let old = SavedViewState::open(Uuid::nil(), filtered(1, None), outer);
        assert_eq!(old.display, None);
        assert_eq!(old.baseline(), outer);
        let mine = DisplayOpts {
            grouping: Grouping::Priority,
            board: true,
            ..Default::default()
        };
        let new = SavedViewState::open(Uuid::nil(), filtered(1, Some(mine)), outer);
        assert_eq!(new.baseline(), mine);
        assert!(!new.filter_dirty());
        assert_eq!(new.stored.clauses.len(), 1);
    }

    #[test]
    fn remote_changes_reach_only_untouched_parts() {
        let outer = DisplayOpts::default();
        let mut s = SavedViewState::open(Uuid::nil(), filtered(1, None), outer);
        let remote = DisplayOpts {
            grouping: Grouping::None,
            ..Default::default()
        };
        // Untouched: both follow.
        let shown = s.adopt(filtered(2, Some(remote)), outer);
        assert_eq!(shown, remote);
        assert_eq!(s.filter.clauses[0].vals, vec![Val::Int(2)]);
        // Locally edited chips and display stay; the baseline moves underneath them.
        s.filter.clauses[0].vals = vec![Val::Int(4)];
        let local = DisplayOpts {
            ordering: OrderBy::Title,
            ..remote
        };
        let shown = s.adopt(filtered(3, None), local);
        assert_eq!(shown, local);
        assert_eq!(s.filter.clauses[0].vals, vec![Val::Int(4)]);
        assert_eq!(s.stored.clauses[0].vals, vec![Val::Int(3)]);
        assert!(s.filter_dirty());
    }

    #[test]
    fn unreadable_display_values_are_ignored() {
        let raw = r#"{"display":{"grouping":"FromTheFuture"},"priority":1}"#;
        let s = SavedViewState::open(Uuid::nil(), raw.into(), DisplayOpts::default());
        assert_eq!(s.display, None);
        assert_eq!(s.stored.clauses.len(), 1);
        // Missing keys of a partial object take their defaults.
        let partial = view_display(r#"{"display":{"board":true}}"#).unwrap();
        assert!(partial.board && partial.grouping == Grouping::Status);
    }
}
