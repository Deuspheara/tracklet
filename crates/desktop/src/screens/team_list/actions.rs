//! Collapsible groups and the list cursor: fold / unfold with their animations, arrow movement over
//! rows and collapsed headers, and the persisted layout.
//!
//! Owns: the `list::*` key actions, `move_cursor`, `set_group_folded`, `toggle_group`,
//! `normalize_list_cursor`, `reveal_groups_of`.
//! Entry points: `wire_list_actions` (root wiring), `toggle_group` (header click).
//! Depends on: `state::ListUi`, `data::{Item, GroupKey}`.
use super::*;
use crate::app::route_key;
use crate::services::list_prefs;
use gpui::{Div, Stateful, actions};

actions!(
    list,
    [
        CollapseGroup,
        ExpandGroup,
        ExtendSelectionUp,
        ExtendSelectionDown,
        SelectAllIssues
    ]
);

/// Most rows that animate when a group folds: more than a screen shows.
const FOLD_ROWS: usize = 24;

/// A place the keyboard cursor can rest in the list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Stop {
    Row(usize, Uuid),
    Header(usize, GroupKey),
}

/// The group a header item stands for.
pub(super) fn header_key(item: &Item) -> Option<GroupKey> {
    match item {
        Item::Header { kind, .. } => Some(GroupKey::Status(*kind)),
        Item::Group { key, .. } => Some(*key),
        _ => None,
    }
}

impl Tracklet {
    /// Read the remembered list and board layout once (the real app only).
    pub(crate) fn ensure_list_prefs(&mut self) {
        if self.nav.persist && !self.list_ui.loaded {
            self.list_ui.loaded = true;
            self.list_ui.prefs = list_prefs::load(self.workspace_id());
        }
    }

    /// Write the layout after a change (the real app only).
    pub(crate) fn save_list_prefs(&self) {
        if self.nav.persist {
            list_prefs::save(self.workspace_id(), &self.list_ui.prefs);
        }
    }

    /// Whether the open view has group `key` collapsed.
    pub(crate) fn group_folded(&self, key: GroupKey) -> bool {
        self.list_ui.is_folded(&route_key(&self.view), key)
    }

    /// The collapsed header the keyboard cursor is on, if it is on one.
    pub(crate) fn header_cursor(&self) -> Option<GroupKey> {
        self.list_ui.header.filter(|_| {
            self.cursor >= self.issue_count
                && !self.showing_board()
                && !matches!(self.view, View::Inbox)
        })
    }

    /// Whether the issue at query index `ix` has a row of its own right now.
    pub(crate) fn row_visible(&self, ix: usize) -> bool {
        let Some(id) = self.query.ids().get(ix) else {
            return false;
        };
        !self.list_ui.closing.contains(id)
            && self
                .issue_pos
                .get(ix)
                .and_then(|p| self.items.get(*p))
                .is_some_and(|i| *i == Item::Issue(*id))
    }

    /// The cursor is on an issue the list does not show (its group is collapsed).
    pub(crate) fn cursor_hidden(&self) -> bool {
        !self.showing_board()
            && !matches!(self.view, View::Inbox)
            && self.cursor < self.issue_count
            && !self.row_visible(self.cursor)
    }

    fn stop_at(&self, ix: usize) -> Option<Stop> {
        match self.items.get(ix)? {
            Item::Issue(id) => (!self.list_ui.closing.contains(id)).then_some(Stop::Row(ix, *id)),
            item => {
                let key = header_key(item)?;
                self.group_folded(key).then_some(Stop::Header(ix, key))
            }
        }
    }

    pub(super) fn header_item(&self, key: GroupKey) -> Option<usize> {
        self.items.iter().position(|i| header_key(i) == Some(key))
    }

    /// Item index the cursor is at (the header when it rests on, or inside, a collapsed group).
    fn cursor_item(&self) -> Option<usize> {
        match self.header_cursor() {
            Some(k) => self.header_item(k),
            None => self.issue_pos.get(self.cursor).copied(),
        }
    }

    fn set_stop(&mut self, stop: Stop, cx: &mut Context<Self>) {
        let ix = match stop {
            Stop::Row(ix, id) => {
                if let Some(q) = self.query.ids().iter().position(|x| *x == id) {
                    self.cursor = q;
                    self.list_ui.header = None;
                    self.list_ui.last_visible = q;
                    let ids = self.query.ids().to_vec();
                    self.sync.prefetch_focus(&ids, q);
                }
                ix
            }
            Stop::Header(ix, key) => {
                self.cursor = self.issue_count;
                self.list_ui.header = Some(key);
                ix
            }
        };
        self.list_state.scroll_to_reveal_item(ix);
        cx.notify();
    }

    /// Up / Down (`J` / `K`): the next row or collapsed header. Board and inbox move their own way.
    pub(crate) fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        // These pages keep their own cursor.
        let own = matches!(
            self.view,
            View::Inbox | View::Initiatives | View::Initiative(_)
        );
        if self.showing_board() || own || self.detail.is_some() {
            return self.select_delta(delta, cx);
        }
        let Some(mut at) = self.cursor_item() else {
            return;
        };
        let mut found = None;
        let mut left = delta.unsigned_abs();
        while left > 0 {
            let next = at as isize + delta.signum();
            if next < 0 || next as usize >= self.items.len() {
                break;
            }
            at = next as usize;
            if let Some(stop) = self.stop_at(at) {
                found = Some(stop);
                left -= 1;
            }
        }
        match found {
            Some(stop) => self.set_stop(stop, cx),
            None => {
                // At an end: keep the place but make sure it is on screen.
                if let Some(at) = self.cursor_item() {
                    self.list_state.scroll_to_reveal_item(at);
                }
                cx.notify();
            }
        }
    }

    /// How the open list is grouped (flat My Issues tabs have no groups).
    pub(crate) fn list_grouping(&self) -> Grouping {
        if self.view == View::MyIssues && self.my_ui.tab.flat() {
            Grouping::None
        } else {
            self.fx.display.grouping
        }
    }

    /// Keep the cursor on something visible: a row hidden by a collapsed group hands it to the next
    /// visible row in the direction it was going (else the other way, else the header itself).
    /// An open issue may be a hidden one: its previous / next buttons walk every issue.
    pub(crate) fn normalize_list_cursor(&mut self) {
        if !self.list_has_keys() {
            return;
        }
        if let Some(key) = self.header_cursor() {
            if self.group_folded(key) && self.header_item(key).is_some() {
                return;
            }
            self.list_ui.header = None;
            self.cursor = self.issue_count.saturating_sub(1);
        }
        if !self.list_ui.any_folded(&route_key(&self.view)) || !self.cursor_hidden() {
            self.list_ui.last_visible = self.cursor;
            return;
        }
        let from = self.cursor;
        let mut down = (from..self.issue_count).filter(|i| self.row_visible(*i));
        let mut up = (0..from).rev().filter(|i| self.row_visible(*i));
        let next = if from < self.list_ui.last_visible {
            up.next().or_else(|| down.next())
        } else {
            down.next().or_else(|| up.next())
        };
        match next {
            Some(i) => self.cursor = i,
            None => {
                let key = self
                    .issue_pos
                    .get(from)
                    .and_then(|p| self.items.get(*p))
                    .and_then(header_key);
                if let Some(key) = key {
                    self.cursor = self.issue_count;
                    self.list_ui.header = Some(key);
                }
            }
        }
    }

    /// Click on a group header: collapse or expand it.
    pub(crate) fn toggle_group(&mut self, key: GroupKey, cx: &mut Context<Self>) {
        let folded = self.group_folded(key);
        self.set_group_folded(key, !folded, cx);
    }

    /// Issues of the open view that belong to group `key`, in list order.
    fn group_members(&self, key: GroupKey) -> Vec<Uuid> {
        let lookup = self.lookup.clone();
        self.sync.read(|c| {
            self.query
                .ids()
                .iter()
                .copied()
                .filter(|id| {
                    c.pool
                        .get(ModelKind::Issue, *id)
                        .and_then(|r| GroupKey::of(key.grouping(), r, &lookup))
                        == Some(key)
                })
                .collect()
        })
    }

    /// Collapse (rows slide shut) or expand (rows grow back) a group of the open view.
    pub(crate) fn set_group_folded(&mut self, key: GroupKey, folded: bool, cx: &mut Context<Self>) {
        let route = route_key(&self.view);
        let members = self.group_members(key);
        if !self.list_ui.set_folded(&route, key, folded) {
            return;
        }
        self.list_ui.generation += 1;
        let generation = self.list_ui.generation;
        self.list_ui.closing.clear();
        self.list_ui.opening.clear();
        let animate = self.exits.animates();
        let cursor_id = self.query.ids().get(self.cursor).copied();
        if folded {
            // Hidden rows cannot stay selected: bulk actions only reach what the user can see.
            for id in &members {
                self.multi.remove(id);
                self.list_ui.base.remove(id);
            }
            if animate {
                self.list_ui.closing = members.iter().take(FOLD_ROWS).copied().collect();
            }
            if cursor_id.is_some_and(|c| members.contains(&c)) {
                self.cursor = self.issue_count;
                self.list_ui.header = Some(key);
            }
        } else if animate {
            self.list_ui.opening = members.iter().take(FOLD_ROWS).copied().collect();
        }
        self.rebuild_items();
        if self.header_cursor() == Some(key)
            && let Some(ix) = self.header_item(key)
        {
            self.list_state.scroll_to_reveal_item(ix);
        }
        self.save_list_prefs();
        if animate {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(ui::motion::BASE + ui::motion::EXIT_SLACK)
                    .await;
                this.update(cx, |t, cx| t.finish_fold(generation, cx)).ok();
            })
            .detach();
        }
        cx.notify();
    }

    fn finish_fold(&mut self, generation: u64, cx: &mut Context<Self>) {
        if self.list_ui.generation != generation {
            return;
        }
        self.list_ui.opening.clear();
        if !std::mem::take(&mut self.list_ui.closing).is_empty() {
            self.rebuild_items();
        }
        cx.notify();
    }

    /// `ids` were just created, or had `field` edited: open the groups they are now in.
    pub(crate) fn reveal_groups_of(&mut self, ids: &[Uuid], field: Option<&str>) {
        let grouping = self.list_grouping();
        let by = match grouping {
            Grouping::Status => "state_id",
            Grouping::Assignee => "assignee_id",
            Grouping::Priority => "priority",
            Grouping::Project => "project_id",
            Grouping::Cycle => "cycle_id",
            Grouping::Label => "label_ids",
            Grouping::Parent | Grouping::Milestone | Grouping::Team | Grouping::None => return,
        };
        let route = route_key(&self.view);
        if field.is_some_and(|f| f != by) || !self.list_ui.any_folded(&route) {
            return;
        }
        let lookup = self.lookup.clone();
        let keys: Vec<GroupKey> = self.sync.read(|c| {
            ids.iter()
                .filter_map(|id| c.pool.get(ModelKind::Issue, *id))
                .filter_map(|r| GroupKey::of(grouping, r, &lookup))
                .collect()
        });
        let mut changed = false;
        for key in keys {
            changed |= self.list_ui.set_folded(&route, key, false);
        }
        if changed {
            self.save_list_prefs();
            self.rebuild_items();
        }
    }

    /// The grouped list is what the arrow keys act on (not a board, the inbox or an open issue).
    fn list_has_keys(&self) -> bool {
        !self.showing_board() && !matches!(self.view, View::Inbox) && self.detail.is_none()
    }

    /// `Left`: collapse the cursor's group (and rest on its header).
    fn collapse_at_cursor(&mut self, cx: &mut Context<Self>) {
        if !self.list_has_keys() {
            return;
        }
        if self.header_cursor().is_some() {
            return;
        }
        let Some(at) = self.cursor_item() else { return };
        let Some((ix, key)) = (0..=at.min(self.items.len().saturating_sub(1)))
            .rev()
            .find_map(|i| Some((i, header_key(self.items.get(i)?)?)))
        else {
            return;
        };
        self.cursor = self.issue_count;
        self.list_ui.header = Some(key);
        self.set_group_folded(key, true, cx);
        self.list_state.scroll_to_reveal_item(ix);
        cx.notify();
    }

    /// `Right`: expand the header under the cursor; on an expanded group step into it.
    fn expand_at_cursor(&mut self, cx: &mut Context<Self>) {
        if !self.list_has_keys() {
            return;
        }
        let Some(key) = self.header_cursor() else {
            return;
        };
        self.set_group_folded(key, false, cx);
        // Onto the first row of the group, so the next arrows walk it.
        if let Some(ix) = self.header_item(key)
            && let Some(stop @ Stop::Row(..)) = self.stop_at(ix + 1)
        {
            self.set_stop(stop, cx);
        }
    }

    /// The `list::*` key actions.
    pub(crate) fn wire_list_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let kbd = || KBD_NAV.store(true, std::sync::atomic::Ordering::Relaxed);
        root.on_action(cx.listener(move |this, _: &CollapseGroup, _, cx| {
            kbd();
            this.collapse_at_cursor(cx)
        }))
        .on_action(cx.listener(move |this, _: &ExpandGroup, _, cx| {
            kbd();
            this.expand_at_cursor(cx)
        }))
        .on_action(cx.listener(move |this, _: &ExtendSelectionUp, _, cx| {
            kbd();
            this.extend_selection(-1, cx)
        }))
        .on_action(cx.listener(move |this, _: &ExtendSelectionDown, _, cx| {
            kbd();
            this.extend_selection(1, cx)
        }))
        .on_action(cx.listener(|this, _: &SelectAllIssues, _, cx| this.select_all_issues(cx)))
    }
}
