//! Data sync: react to pool changes, rebuild the live query, flat list items and inbox.
//! Owns: `impl Tracklet` methods for this concern. Entry points: on_data, rebuild_query, rebuild_items.
use crate::app::Tracklet;
use crate::data::View;
use crate::data::*;
use crate::i18n;
use gpui::Context;
use model::*;
use std::sync::Arc;
use sync_client::{Change, ChangeKind, LiveQuery};
use web_time::Instant;

/// The sync client speaks English; a refusal's reason is the server's own text.
fn sync_words(toast: String) -> String {
    if let Some(why) = toast.strip_prefix("Change rejected: ") {
        i18n::fill(i18n::t(i18n::MAC_APP_CHANGE_REJECTED), "reason", why)
    } else if let Some(n) = toast.strip_prefix("Unsent changes kept aside: ") {
        i18n::fill(i18n::t(i18n::MAC_APP_UNSENT_KEPT), "count", n)
    } else {
        toast
    }
}

/// `issue` and the parents above it that are listed in the same group (`same`), top first.
fn family<'a>(
    issue: &'a Row,
    above: &'a std::collections::HashMap<uuid::Uuid, Row>,
    same: impl Fn(&Row) -> bool,
) -> Vec<&'a Row> {
    let mut chain = vec![issue];
    let mut at = issue;
    // The server refuses parent loops; the cap also ends one that has not synced away yet.
    while chain.len() < 8
        && let Some(p) = at.id_field("parent_id").and_then(|p| above.get(&p))
        && same(p)
        && !chain.iter().any(|c| c.id == p.id)
    {
        chain.push(p);
        at = p;
    }
    chain.reverse();
    chain
}

impl Tracklet {
    // ------------------------------------------------------------------ data flow
    /// Show what the sync runtime has to say. Also called at start: offline, no data arrives.
    pub(crate) fn show_sync_notices(&mut self) {
        for t in self.sync.drain_toasts() {
            self.toasts.push((sync_words(t), Instant::now()));
        }
    }

    /// Called whenever the runtime queued messages: apply once, update derived data incrementally.
    pub fn on_data(&mut self, cx: &mut Context<Self>) {
        self.sync.pump();
        let (changes, lookup_dirty) = self.sync.with_core(|c| {
            let ch = c.pool.take_changes();
            let dirty = ch.iter().any(|x| {
                !matches!(
                    x.model,
                    ModelKind::Issue
                        | ModelKind::Comment
                        | ModelKind::IssueHistory
                        | ModelKind::Notification
                        | ModelKind::Attachment
                        | ModelKind::Reaction
                        | ModelKind::GitLink
                        | ModelKind::ExternalLink
                        | ModelKind::IssueWorkspace
                        | ModelKind::IssueDescriptionVersion
                        | ModelKind::IssueActivity
                        | ModelKind::DocumentVersion
                        | ModelKind::DocumentComment
                )
            });
            (ch, dirty)
        });
        self.notify_arrivals(&changes, cx);
        // Once, as soon as a full sync has come in: an older build's local choices move over.
        self.move_local_subscriptions(cx);
        self.show_sync_notices();
        if changes.is_empty() {
            cx.notify();
            return;
        }
        self.data_gen += 1;
        for change in changes.iter().filter(|c| c.model == ModelKind::Issue) {
            self.board_ui.remeasure(change.id);
            // A sub-issue also changes its parent's progress chip.
            let parent = self.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, change.id)
                    .and_then(|r| r.id_field("parent_id"))
            });
            if let Some(parent) = parent {
                self.board_ui.remeasure(parent);
            }
        }
        if lookup_dirty {
            self.board_ui.remeasure_all();
        }
        self.begin_remote_exits(&changes, cx);
        self.begin_remote_inbox_exits(&changes, cx);
        self.resurface_notifications(&changes);
        if lookup_dirty
            || changes
                .iter()
                .any(|c| matches!(c.model, ModelKind::Issue | ModelKind::IssueHistory))
        {
            self.invalidate_insights();
        }
        if lookup_dirty {
            self.lookup = Arc::new(self.sync.read(Lookup::build));
            self.refresh_saved_view();
            self.rebuild_query(cx);
        } else {
            let (q, times) = (&mut self.query, &self.lookup.activity);
            let changed = self.sync.read(|c| {
                // New times re-sort and re-filter their issue like an edit of the issue.
                let mut all = changes.clone();
                all.extend(
                    changes
                        .iter()
                        .filter(|x| x.model == ModelKind::IssueActivity)
                        .map(|x| Change {
                            model: ModelKind::Issue,
                            id: times.apply(&c.pool, x.id),
                            kind: ChangeKind::Updated,
                        }),
                );
                q.apply(&c.pool, &all)
            });
            if changed {
                self.rebuild_items();
            }
            // Such filters compare rows other than the issue's own: evaluate them again.
            let about = |m: ModelKind| {
                matches!(
                    m,
                    ModelKind::Issue
                        | ModelKind::Comment
                        | ModelKind::Attachment
                        | ModelKind::GitLink
                        | ModelKind::ExternalLink
                        | ModelKind::Notification
                )
            };
            if self.filtering_on_facts() && changes.iter().any(|c| about(c.model)) {
                self.rebuild_query(cx);
            }
        }
        if changes.iter().any(|c| c.model == ModelKind::Notification)
            || matches!(self.view, View::Inbox)
        {
            self.rebuild_inbox();
        }
        if self.view == View::Search
            && changes
                .iter()
                .any(|c| matches!(c.model, ModelKind::Issue | ModelKind::Comment))
        {
            self.search_refresh(cx);
        }
        self.sync_detail_from_pool(cx);
        self.sync_document(cx);
        cx.notify();
    }
    /// After a local mutation: the pool already changed in the same frame.
    pub fn after_local(&mut self, cx: &mut Context<Self>) {
        self.on_data(cx);
    }
    pub fn rebuild_inbox(&mut self) {
        self.inbox = self.inbox_visible();
        self.want_reaction_news();
    }
    pub fn unread_count(&self) -> usize {
        self.sync.read(|c| {
            self.inbox
                .iter()
                .filter(|id| {
                    c.pool
                        .get(ModelKind::Notification, **id)
                        .is_some_and(|r| r.get("read_at").is_some_and(Value::is_null))
                })
                .count()
        })
    }
    /// The filters showing: the page's and the open saved view's.
    fn showing_filters(&self) -> impl Iterator<Item = &Filter> {
        std::iter::once(&self.filter).chain(self.fx.saved.as_ref().map(|s| &s.filter))
    }

    fn filtering_on_facts(&self) -> bool {
        let d = &self.fx.display;
        // Grouping by parent names parents from the same facts, and nesting orders rows by
        // other rows.
        d.grouping == Grouping::Parent
            || d.sub_grouping == Grouping::Parent
            || d.nested
            || self
                .showing_filters()
                .any(|f| f.has(&|c| c.field.needs_facts()))
    }

    /// Read what the milestone, relation, link and subscriber filters compare, and ask for the
    /// rows behind them that are loaded issue by issue.
    pub(crate) fn refresh_filter_facts(&self) {
        let lazy = |f: &Filter| {
            f.has(&|c| matches!(c.field, FilterField::Links | FilterField::Subscriber))
        };
        if self.showing_filters().any(lazy) {
            let issues: Vec<uuid::Uuid> = self
                .sync
                .read(|c| c.pool.all(ModelKind::Issue).map(|r| r.id).collect());
            for id in issues {
                for model in [
                    ModelKind::Comment,
                    ModelKind::Attachment,
                    ModelKind::GitLink,
                    ModelKind::ExternalLink,
                ] {
                    self.sync.want(model, "issue_id", id);
                }
            }
        }
        let mine = self.apply_subscription_overrides(self.subscribed_issue_ids());
        let facts = self.sync.read(|c| Facts::read(&c.pool, mine));
        self.lookup.facts.set(facts);
    }

    pub fn rebuild_query(&mut self, cx: &mut Context<Self>) {
        if self.filtering_on_facts() {
            self.refresh_filter_facts();
        }
        let (lookup, filter, view, me) = (
            self.lookup.clone(),
            self.filter.clone(),
            self.view.clone(),
            self.me,
        );
        let ranks = Arc::new(lookup.state_rank());
        let my_tab = self.my_ui.tab;
        let subscribed = if view == View::MyIssues && my_tab == crate::screens::MyTab::Subscribed {
            self.apply_subscription_overrides(self.subscribed_issue_ids())
        } else {
            Default::default()
        };
        let triage_page = matches!(view, View::Triage(_));
        let flat = triage_page || view == View::MyIssues && my_tab.flat();
        let snoozed_too = self.triage_snoozed_too;
        let today = today();
        let disp = self.fx.display;
        let now = display_now_ms();
        let filter = filter.prepared();
        // A saved view's own chips (the working copy, which may carry unsaved edits).
        let saved: Option<Filter> = self.fx.saved.as_ref().map(|s| s.filter.prepared());
        // Queued issues show on their triage page, and elsewhere only when a filter asks.
        let queued_too =
            filter.asks_for_triage() || saved.as_ref().is_some_and(Filter::asks_for_triage);
        // A team's view lists that team's issues, whatever its chips say.
        let view_team = match view {
            View::Saved(id) => self.view_team(id),
            _ => None,
        };
        let ranks2 = ranks.clone();
        let l2 = lookup.clone();
        let l3 = lookup.clone();
        let times = lookup.activity.clone();
        let times2 = times.clone();
        let listed = Arc::new(move |r: &Row| {
            if !matches!(r.get("archived_at"), Some(Value::Null)) {
                return false;
            }
            if !disp.show_sub_issues && r.id_field("parent_id").is_some() {
                return false;
            }
            if disp.completed != Completed::All
                && r.id_field("state_id")
                    .and_then(|s| l2.states.get(&s))
                    .is_some_and(|s| s.kind >= STATE_DONE)
            {
                // Finished when it got the status it finished in.
                let age = (now - times2.of(r).state_since) / 86_400_000;
                match disp.completed {
                    Completed::None => return false,
                    Completed::Week if age > 7 => return false,
                    Completed::Month if age > 30 => return false,
                    _ => {}
                }
            }
            if !triage_page && !queued_too && l2.waiting(r.id) {
                return false;
            }
            let in_view = match &view {
                View::Triage(t) => l2.in_queue(*t, r.id, now, snoozed_too),
                View::MyIssues => match my_tab {
                    crate::screens::MyTab::Assigned => r.id_field("assignee_id") == Some(me),
                    crate::screens::MyTab::Created => r.id_field("creator_id") == Some(me),
                    crate::screens::MyTab::Subscribed => subscribed.contains(&r.id),
                    crate::screens::MyTab::Activity => false,
                },
                View::Team(t) | View::Board(t) => r.id_field("team_id") == Some(*t),
                View::Project(p) => r.id_field("project_id") == Some(*p),
                View::Cycle(c) => r.id_field("cycle_id") == Some(*c),
                View::Saved(_) => {
                    view_team.is_none_or(|t| r.id_field("team_id") == Some(t))
                        && saved.as_ref().is_none_or(|f| f.matches(r, &l2, today))
                }
                View::Inbox
                | View::Projects
                | View::Initiatives
                | View::Initiative(_)
                | View::Cycles
                | View::Views
                | View::TeamProjects(_)
                | View::TeamCycles(_)
                | View::TeamViews(_)
                | View::Gallery
                | View::Settings(_)
                | View::Search
                | View::Archive(_)
                | View::Documents(_)
                | View::Document(_)
                | View::Drafts
                | View::Agent(_)
                | View::Pulse
                | View::Dashboards
                | View::Dashboard(_) => false,
            };
            in_view && filter.matches(r, &l2, today)
        });
        // Nesting needs the parents themselves: those this list shows, by id.
        let above: std::collections::HashMap<uuid::Uuid, Row> = if disp.nested && !flat {
            self.sync.read(|c| {
                c.pool
                    .all(ModelKind::Issue)
                    .filter_map(|r| r.id_field("parent_id"))
                    .filter_map(|p| c.pool.get(ModelKind::Issue, p))
                    .filter(|p| listed(p))
                    .map(|p| (p.id, p.clone()))
                    .collect()
            })
        } else {
            Default::default()
        };
        let mut q = LiveQuery::new(
            ModelKind::Issue,
            move |r| listed(r),
            move |a, b| {
                if flat {
                    // Created / Subscribed tabs: newest first (then highest number).
                    return b
                        .int("created_at")
                        .cmp(&a.int("created_at"))
                        .then_with(|| b.int("number").cmp(&a.int("number")));
                }
                let rank = |r: &Row| {
                    let sub = GroupKey::of(disp.sub_grouping, r, &l3).map(|k| k.rank(&l3));
                    // Group order (status: started, todo, backlog, done, canceled).
                    let g = GroupKey::of(disp.grouping, r, &l3).map(|k| k.rank(&l3));
                    // Borrowed: this runs for every comparison of the sort.
                    let st = (disp.grouping == Grouping::Status)
                        .then(|| r.id_field("state_id"))
                        .flatten()
                        .and_then(|s| ranks2.get(&s))
                        .map_or("", |(_, p)| p.as_str());
                    (g, st, sub)
                };
                let done = |r: &Row| {
                    r.id_field("state_id")
                        .and_then(|s| ranks2.get(&s))
                        .is_some_and(|(k, _)| *k >= STATE_DONE)
                };
                let order = |a: &Row, b: &Row| {
                    if disp.completed_recency && done(a) && done(b) {
                        times.of(b).state_since.cmp(&times.of(a).state_since)
                    } else {
                        order_cmp(&disp, &times, a, b)
                    }
                };
                rank(a).cmp(&rank(b)).then_with(|| {
                    if above.is_empty() {
                        return order(a, b);
                    }
                    // Families stay together: compare the chains from the top parent down, so a
                    // parent comes before its sub-issues and siblings keep the list's order.
                    let same = rank(a);
                    let chain = |r| family(r, &above, |p| rank(p) == same);
                    let (x, y) = (chain(a), chain(b));
                    x.iter()
                        .zip(&y)
                        .map(|(a, b)| order(a, b).then(a.id.cmp(&b.id)))
                        .find(|o| o.is_ne())
                        .unwrap_or_else(|| x.len().cmp(&y.len()))
                })
            },
        );
        self.sync.read(|c| q.fill(&c.pool));
        self.query = q;
        self.invalidate_insights();
        self.rebuild_items();
        self.rebuild_inbox();
        let _ = cx;
    }
    pub fn rebuild_items(&mut self) {
        self.data_gen += 1;
        self.ensure_list_prefs();
        let route = crate::app::route_key(&self.view);
        let any_folded = self.list_ui.any_folded(&route);
        let ids = self.query.ids().to_vec();
        let lookup = self.lookup.clone();
        let disp = self.fx.display;
        let flat = matches!(self.view, View::Triage(_))
            || self.view == View::MyIssues && self.my_ui.tab.flat();
        let g = if flat { Grouping::None } else { disp.grouping };
        let second = if flat || disp.sub_grouping == disp.grouping {
            Grouping::None
        } else {
            disp.sub_grouping
        };
        let nested = disp.nested && !flat;
        let filter = self.filter.prepared();
        let scope = match &self.view {
            View::Team(t) | View::Board(t) if !filter.is_empty() => Some(*t),
            _ => None,
        };
        let today = today();
        let (items, pos, hidden, depth) = self.sync.read(|c| {
            let keys: Vec<Option<GroupKey>> = ids
                .iter()
                .map(|id| {
                    c.pool
                        .get(ModelKind::Issue, *id)
                        .and_then(|r| GroupKey::of(g, r, &lookup))
                })
                .collect();
            // Groups in query order (the query is already sorted by group rank).
            let mut groups: Vec<(Option<GroupKey>, Vec<usize>)> = vec![];
            for (i, k) in keys.iter().enumerate() {
                match groups.last_mut() {
                    Some((lk, v)) if lk == k => v.push(i),
                    _ => groups.push((*k, vec![i])),
                }
            }
            if disp.show_empty_groups && !flat {
                let all: Vec<GroupKey> = match g {
                    Grouping::Status => (0..=4).map(GroupKey::Status).collect(),
                    Grouping::Priority => (0..=4).map(GroupKey::Priority).collect(),
                    _ => vec![],
                };
                for k in all {
                    if !groups.iter().any(|(gk, _)| *gk == Some(k)) {
                        groups.push((Some(k), vec![]));
                    }
                }
                groups.sort_by_key(|(k, _)| k.map(|k| k.rank(&lookup)));
            }
            let mut items = Vec::with_capacity(ids.len() + groups.len());
            let mut pos = vec![0usize; ids.len()];
            let sub_keys: Vec<Option<GroupKey>> = ids
                .iter()
                .map(|id| {
                    c.pool
                        .get(ModelKind::Issue, *id)
                        .and_then(|r| GroupKey::of(second, r, &lookup))
                })
                .collect();
            // How far each row is indented: one more than its parent listed above it.
            let mut depth = std::collections::HashMap::new();
            for (k, members) in &groups {
                match k {
                    Some(GroupKey::Status(kind)) => items.push(Item::Header {
                        kind: *kind,
                        count: members.len(),
                    }),
                    Some(key) => items.push(Item::Group {
                        key: *key,
                        count: members.len(),
                    }),
                    None => {}
                }
                // A collapsed group lists nothing but the rows still sliding shut; the others
                // point at its header.
                let folded = any_folded && k.is_some_and(|k| self.list_ui.is_folded(&route, k));
                let header = items.len().saturating_sub(1);
                let mut within = None;
                for (n, i) in members.iter().enumerate() {
                    if folded && !self.list_ui.closing.contains(&ids[*i]) {
                        pos[*i] = header;
                        continue;
                    }
                    if let Some(key) = sub_keys[*i]
                        && within != Some(key)
                    {
                        within = Some(key);
                        let count = members[n..]
                            .iter()
                            .take_while(|j| sub_keys[**j] == Some(key))
                            .count();
                        items.push(Item::Sub { key, count });
                    }
                    if nested
                        && let Some(r) = c.pool.get(ModelKind::Issue, ids[*i])
                        && let Some(p) = r.id_field("parent_id")
                    {
                        // Rows are in family order: a parent in this group is already placed.
                        let same = members[..n]
                            .iter()
                            .any(|j| ids[*j] == p && sub_keys[*j] == sub_keys[*i]);
                        if same {
                            let under = depth.get(&p).copied().unwrap_or(0) + 1;
                            depth.insert(r.id, under);
                        }
                    }
                    pos[*i] = items.len();
                    items.push(Item::Issue(ids[*i]));
                }
            }
            let hidden = scope.map_or(0, |t| {
                c.pool
                    .by_index(ModelKind::Issue, "team_id", t)
                    .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
                    .filter(|r| !filter.matches(r, &lookup, today))
                    .count()
            });
            (items, pos, hidden, depth)
        });
        self.fx.hidden = hidden;
        self.issue_count = ids.len();
        self.items = items;
        self.list_ui.depth = depth;
        self.issue_pos = pos;
        self.splice_row_exits();
        let keep = self.list_state.logical_scroll_top();
        self.list_state.reset(self.items.len());
        self.list_state.scroll_to(keep);
        if self.cursor >= self.issue_count {
            // Past the last issue is where the cursor sits while it is on a collapsed header.
            self.cursor = match self.list_ui.header {
                Some(_) if !self.showing_board() => self.issue_count,
                _ => self.issue_count.saturating_sub(1),
            };
        }
        self.normalize_list_cursor();
    }
}
