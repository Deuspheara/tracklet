//! What the board's columns are and which cards each holds: workflow states by default, or the
//! assignee / priority / project grouping of the display options.
//!
//! Owns: `ColKey`, `board_lists`, `column_name`, `column_change`, hidden and
//! collapsed column preferences.
//! Entry points: `board_lists`, used by rendering, keyboard movement and drops.
//! Depends on: `data::{GroupKey, Grouping}`, `team_list::ListUi` (persisted preferences).
use super::state::ListsKey;
use super::*;
use crate::i18n;
use crate::services::list_prefs::{is_in, set_in};
use std::collections::HashMap;
use std::rc::Rc;

/// One column of a board.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum ColKey {
    /// A workflow state.
    State(Uuid),
    /// A value of another grouping (assignee, priority, project).
    Group(GroupKey),
}

impl ColKey {
    /// Stable text (preferences, probes).
    pub(crate) fn slug(self) -> String {
        match self {
            ColKey::State(s) => format!("state:{s}"),
            ColKey::Group(g) => g.slug(),
        }
    }

    /// Key of the column's scroll position (collisions between groupings are harmless).
    pub(super) fn scroll_id(self) -> Uuid {
        match self {
            ColKey::State(s) => s,
            ColKey::Group(
                GroupKey::Assignee(o)
                | GroupKey::Project(o)
                | GroupKey::Cycle(o)
                | GroupKey::Label(o)
                | GroupKey::Parent(o)
                | GroupKey::Team(o)
                | GroupKey::Milestone(o),
            ) => o.unwrap_or_default(),
            ColKey::Group(GroupKey::Priority(p) | GroupKey::Status(p)) => {
                Uuid::from_u128(p as u128 + 1)
            }
        }
    }
}

impl Tracklet {
    /// What the columns stand for: a grouping the board supports, else statuses.
    pub(crate) fn board_grouping(&self) -> Grouping {
        let chosen = self.fx.display.grouping;
        if chosen.makes_columns() && !self.flat_list() {
            chosen
        } else {
            Grouping::Status
        }
    }

    /// Every column of a board over `teams`, in order (hidden ones included).
    fn board_keys(&self, teams: &[Uuid]) -> Vec<ColKey> {
        let l = &self.lookup;
        let mut groups: Vec<GroupKey> = match self.board_grouping() {
            Grouping::Priority => (0..=4).map(GroupKey::Priority).collect(),
            Grouping::Assignee => {
                // Someone who left keeps a column only while issues still name them.
                let named: std::collections::HashSet<Uuid> = self.sync.read(|c| {
                    let issues = c.pool.all(ModelKind::Issue);
                    issues.filter_map(|r| r.id_field("assignee_id")).collect()
                });
                let shown = l.users.values().filter(|u| {
                    !u.is_agent && (!l.outside.contains(&u.id) || named.contains(&u.id))
                });
                std::iter::once(None)
                    .chain(shown.map(|u| Some(u.id)))
                    .map(GroupKey::Assignee)
                    .collect()
            }
            Grouping::Project => std::iter::once(None)
                .chain(l.projects.iter().map(|p| Some(p.id)))
                .map(GroupKey::Project)
                .collect(),
            _ => {
                let columns = self.status_columns(teams);
                return columns.into_iter().map(ColKey::State).collect();
            }
        };
        groups.sort_by_cached_key(|k| k.rank(l));
        groups.into_iter().map(ColKey::Group).collect()
    }

    /// The columns of a board with the matching issues of each, in board order (sort key).
    pub(crate) fn board_lists(&self, scope: &BoardScope) -> Vec<(ColKey, Vec<Uuid>)> {
        let key = ListsKey {
            data: self.data_gen,
            board: scope.key.clone(),
            teams: scope.teams.clone(),
            grouping: self.board_grouping(),
            lanes: self.lane_grouping(),
        };
        if let Some((built, lists)) = &*self.board_ui.lists.borrow()
            && *built == key
        {
            return lists.to_vec();
        }
        let lists = Rc::new(self.build_board_lists(scope));
        *self.board_ui.lists.borrow_mut() = Some((key, lists.clone()));
        lists.to_vec()
    }

    fn build_board_lists(&self, scope: &BoardScope) -> Vec<(ColKey, Vec<Uuid>)> {
        let grouping = self.board_grouping();
        let mut keys = self.board_keys(&scope.teams);
        let states: Vec<Uuid> = keys
            .iter()
            .filter_map(|k| match k {
                ColKey::State(s) => Some(*s),
                ColKey::Group(_) => None,
            })
            .collect();
        let shown_in = self.stands_for(&scope.teams, &states);
        type Placed = ((Option<(i64, String)>, String), Uuid);
        let mut by: HashMap<ColKey, Vec<Placed>> = HashMap::new();
        self.sync.read(|c| {
            for id in self.query.ids() {
                let Some(r) = c.pool.get(ModelKind::Issue, *id) else {
                    continue;
                };
                if r.id_field("team_id")
                    .is_none_or(|t| !scope.teams.contains(&t))
                {
                    continue;
                }
                let key = match grouping {
                    Grouping::Status => r
                        .id_field("state_id")
                        .and_then(|s| shown_in.get(&s).copied())
                        .map(ColKey::State),
                    g => GroupKey::of(g, r, &self.lookup).map(ColKey::Group),
                };
                if let Some(key) = key {
                    // With swimlanes a column reads lane by lane, which is also the order the
                    // keyboard walks it.
                    let lane = self.lane_of(r).map(|k| k.rank(&self.lookup));
                    by.entry(key)
                        .or_default()
                        .push(((lane, r.str("sort_key").to_string()), *id));
                }
            }
        });
        // Values nobody listed (an agent or a removed member with issues) still get a column.
        let mut extra: Vec<ColKey> = by
            .keys()
            .filter(|k| matches!(k, ColKey::Group(_)) && !keys.contains(k))
            .copied()
            .collect();
        extra.sort_by_key(|k| k.slug());
        keys.extend(extra);
        keys.into_iter()
            .map(|k| {
                let mut v = by.remove(&k).unwrap_or_default();
                v.sort();
                (k, v.into_iter().map(|x| x.1).collect())
            })
            .collect()
    }

    /// Title of a column.
    pub(super) fn column_name(&self, col: ColKey) -> String {
        match col {
            ColKey::State(s) => self
                .lookup
                .states
                .get(&s)
                .map_or_else(String::new, |x| x.name.clone()),
            ColKey::Group(g) => g.name(&self.lookup),
        }
    }

    /// The glyph before a column title.
    pub(super) fn column_lead(&self, col: ColKey, cx: &App) -> AnyElement {
        let t = theme(cx);
        match col {
            ColKey::State(s) => match self.lookup.states.get(&s) {
                Some(s) => status_icon(s.kind, s.color, 14.).into_any_element(),
                None => div().size(px(14.)).into_any_element(),
            },
            ColKey::Group(GroupKey::Priority(p)) => priority_icon(p, cx),
            ColKey::Group(GroupKey::Assignee(Some(u))) => avatar(
                &self.lookup.user_name(u),
                self.lookup.users.get(&u).is_some_and(|x| x.is_agent),
                16.,
            )
            .into_any_element(),
            ColKey::Group(GroupKey::Assignee(None)) => {
                icon("circle-user-round", 16., t.colors.text_quaternary).into_any_element()
            }
            ColKey::Group(_) => icon("box", 14., t.colors.text_tertiary).into_any_element(),
        }
    }

    /// The property a card of `team` takes on when it moves into `col`.
    pub(super) fn column_change(&self, col: ColKey, team: Uuid) -> Option<(&'static str, Value)> {
        let id = |o: Option<Uuid>| o.map_or(Value::Null, Value::Id);
        Some(match col {
            ColKey::State(s) => ("state_id", Value::Id(self.state_for(s, team)?)),
            ColKey::Group(GroupKey::Priority(p)) => ("priority", Value::Int(p)),
            ColKey::Group(GroupKey::Assignee(o)) => ("assignee_id", id(o)),
            ColKey::Group(GroupKey::Project(o)) => ("project_id", id(o)),
            ColKey::Group(_) => return None,
        })
    }

    /// Why a card of `team` cannot go into `col`: its team has no status of that name.
    pub(super) fn column_refusal(&self, col: ColKey, team: Uuid) -> Option<String> {
        let ColKey::State(s) = col else {
            return None;
        };
        self.state_for(s, team).is_none().then(|| {
            let name = self
                .lookup
                .team(team)
                .map_or(i18n::t(i18n::MAC_LISTS_THIS_TEAM), |t| &t.name);
            let said = i18n::fill(i18n::t(i18n::MAC_APP_COLUMN_MISSING_STATUS), "team", name);
            i18n::fill(&said, "status", self.column_name(col))
        })
    }

    /// Hidden by choice.
    pub(super) fn column_hidden(&self, key: &str, col: ColKey) -> bool {
        is_in(&self.list_ui.prefs.hidden, key, &col.slug())
    }

    /// Off the board, among the hidden columns: by choice, or empty while those are not shown.
    pub(super) fn column_shut(&self, key: &str, col: ColKey, cards: usize) -> bool {
        self.column_hidden(key, col) || (cards == 0 && !self.fx.display.show_empty_columns)
    }

    pub(super) fn column_narrow(&self, key: &str, col: ColKey) -> bool {
        is_in(&self.list_ui.prefs.narrow, key, &col.slug())
    }

    /// Hide or show a column of the board remembered as `key`.
    pub(super) fn set_column_hidden(&mut self, key: &str, col: ColKey, on: bool) {
        set_in(&mut self.list_ui.prefs.hidden, key, &col.slug(), on);
        self.save_list_prefs();
    }

    /// Collapse a column to a strip, or open it again.
    pub(super) fn set_column_narrow(&mut self, key: &str, col: ColKey, on: bool) {
        set_in(&mut self.list_ui.prefs.narrow, key, &col.slug(), on);
        self.save_list_prefs();
    }

    /// Show every column of the board again.
    pub(super) fn show_all_columns(&mut self, key: &str) {
        self.list_ui.prefs.hidden.remove(key);
        self.save_list_prefs();
    }

    /// Capture only: the first column collapsed and the second hidden, or its menu open.
    pub(crate) fn capture_board_columns(&mut self, menu: bool) {
        let Some(scope) = self.board_scope() else {
            return;
        };
        let keys = self.board_keys(&scope.teams);
        if menu {
            self.board_ui.menu = keys.get(1).copied();
        } else if let [first, second, ..] = keys[..] {
            self.set_column_narrow(&scope.key, first, true);
            self.set_column_hidden(&scope.key, second, true);
        }
    }

    /// Cards of the open (not hidden, not collapsed) columns, column after column.
    pub(crate) fn board_order(&self) -> Vec<Uuid> {
        let Some(scope) = self.board_scope() else {
            return vec![];
        };
        self.board_lists(&scope)
            .into_iter()
            .filter(|(c, ids)| {
                !self.column_shut(&scope.key, *c, ids.len()) && !self.column_narrow(&scope.key, *c)
            })
            .flat_map(|(_, ids)| ids.into_iter().take(props::COL_CARD_CAP))
            .collect()
    }
}
