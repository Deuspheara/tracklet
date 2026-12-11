//! Filter / display mutations on `Tracklet` and the value lists behind each filter field.
//!
//! Owns: open/close/toggle of menus, filter edits, display option edits, list<->board mode, field values and counts.
//! Entry points: `open_menu`, `close_menu`, `edit_filter`, `set_display_opts`, `filter_field_values`.
//! Depends on: `super::state`, `super::entry`.
use super::*;
use crate::i18n;

impl Tracklet {
    // ------------------------------------------------------------------ open / close
    pub(crate) fn open_menu(&mut self, m: Menu, window: &mut Window, cx: &mut Context<Self>) {
        self.fx.group_target = None;
        self.fx.menu = Some(m);
        self.fx.pointer = None;
        self.fx.aim = None;
        window.focus(&self.fx.focus, cx);
        cx.notify();
    }

    pub(crate) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fx.aim = None;
        if self.fx.menu.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    pub(crate) fn toggle_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            self.fx.menu.as_ref().map(|m| &m.kind),
            Some(MenuKind::Filter)
        ) {
            self.close_menu(window, cx);
        } else {
            self.open_menu(Menu::new(MenuKind::Filter), window, cx);
        }
    }

    pub(crate) fn toggle_display_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            self.fx.menu.as_ref().map(|m| &m.kind),
            Some(MenuKind::Display)
        ) {
            self.close_menu(window, cx);
        } else {
            self.open_menu(Menu::new(MenuKind::Display), window, cx);
        }
    }

    pub(crate) fn apply_filter_change(&mut self, cx: &mut Context<Self>) {
        self.cursor = 0;
        self.rebuild_query(cx);
        cx.notify();
    }

    pub(crate) fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.filter = Filter::default();
        self.apply_filter_change(cx);
    }

    /// Edit the chip list (legacy fields are migrated into clauses first).
    pub(crate) fn edit_filter(&mut self, f: impl FnOnce(&mut Filter), cx: &mut Context<Self>) {
        self.filter.migrate();
        f(&mut self.filter);
        self.filter.prune();
        self.apply_filter_change(cx);
    }

    pub(crate) fn set_display_opts(
        &mut self,
        f: impl FnOnce(&mut DisplayOpts),
        cx: &mut Context<Self>,
    ) {
        let before = self.fx.display;
        f(&mut self.fx.display);
        let after = self.fx.display;
        if (before.props != after.props)
            && before
                == (DisplayOpts {
                    props: after.props,
                    ..before
                })
        {
            cx.notify();
            return;
        }
        if before != after {
            self.rebuild_query(cx);
        }
        cx.notify();
    }

    /// List <-> Board: another route for a team (the filter stays), a display option of a saved
    /// view, a remembered choice for My issues, a project or a cycle.
    pub(crate) fn set_layout_mode(
        &mut self,
        board: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.view, View::Saved(_)) {
            return self.set_display_opts(|d| d.board = board, cx);
        }
        if let Some(page) = self.page_layout_key() {
            if board {
                self.nav.board_pages.insert(page);
            } else {
                self.nav.board_pages.remove(&page);
            }
            self.nav.dirty = true;
            self.rebuild_query(cx);
            cx.notify();
            return;
        }
        let target = match (&self.view, board) {
            (View::Team(t), true) => View::Board(*t),
            (View::Board(t), false) => View::Team(*t),
            _ => return,
        };
        let f = self.filter.clone();
        self.set_view(target, window, cx);
        self.filter = f;
        self.rebuild_query(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------ values of a field
    /// Selectable values for a filter field: (value, leading glyph, label).
    pub(crate) fn filter_field_values(&self, f: FilterField, cx: &App) -> Vec<(Val, Lead, String)> {
        let t = theme(cx);
        let l = &self.lookup;
        match f {
            FilterField::Status => (0..=4)
                .map(|k| {
                    (
                        Val::Int(k),
                        Lead::Status(k, t.status_color(k)),
                        kind_label(k).into(),
                    )
                })
                .collect(),
            FilterField::Assignee | FilterField::Creator => {
                let mut v = vec![];
                if f == FilterField::Assignee {
                    v.push((
                        Val::Unset,
                        Lead::Icon("circle-user-round"),
                        i18n::t(i18n::MAC_LISTS_NO_ASSIGNEE).into(),
                    ));
                }
                v.push((
                    Val::Me,
                    Lead::Avatar(l.user_name(l.me), false),
                    i18n::t(i18n::MAC_LISTS_ME).into(),
                ));
                let mut users: Vec<_> = l.users.values().filter(|u| u.id != l.me).collect();
                users.sort_by(|a, b| {
                    (a.is_agent, a.name.to_lowercase()).cmp(&(b.is_agent, b.name.to_lowercase()))
                });
                v.extend(users.into_iter().map(|u| {
                    (
                        Val::Id(u.id),
                        Lead::Avatar(u.name.clone(), u.is_agent),
                        u.name.clone(),
                    )
                }));
                v
            }
            FilterField::Priority => [1, 2, 3, 4, 0]
                .into_iter()
                .map(|p| (Val::Int(p), Lead::Prio(p), priority_label(p).into()))
                .collect(),
            FilterField::Label => {
                let mut ls: Vec<_> = l.labels.values().collect();
                ls.sort_by_key(|x| x.name.to_lowercase());
                let mut v: Vec<_> = ls
                    .into_iter()
                    .map(|x| (Val::Id(x.id), Lead::Dot(x.color), x.name.clone()))
                    .collect();
                v.push((
                    Val::Unset,
                    Lead::Icon("tag"),
                    i18n::t(i18n::MAC_LISTS_NO_LABEL).into(),
                ));
                v
            }
            FilterField::Project => {
                let mut v: Vec<_> = l
                    .projects
                    .iter()
                    .map(|p| (Val::Id(p.id), Lead::Icon("box"), p.name.clone()))
                    .collect();
                v.push((
                    Val::Unset,
                    Lead::Icon("box"),
                    i18n::t(i18n::MAC_LISTS_NO_PROJECT).into(),
                ));
                v
            }
            FilterField::Cycle => {
                let team = self.current_team();
                let mut v: Vec<_> = l
                    .cycles
                    .iter()
                    .filter(|c| Some(c.team) == team)
                    .rev()
                    .map(|c| (Val::Id(c.id), Lead::Icon("refresh-cw"), c.name.clone()))
                    .collect();
                v.push((
                    Val::Unset,
                    Lead::Icon("refresh-cw"),
                    i18n::t(i18n::MAC_LISTS_NO_CYCLE).into(),
                ));
                v
            }
            FilterField::Due => [
                ("overdue", i18n::t(i18n::MAC_LISTS_OVERDUE)),
                ("today", i18n::t(i18n::MAC_LISTS_TODAY)),
                ("week", i18n::t(i18n::MAC_LISTS_NEXT7_DAYS)),
                ("none", i18n::t(i18n::MAC_LISTS_NO_DUE_DATE)),
            ]
            .into_iter()
            .map(|(k, n)| (Val::Text(k.into()), Lead::Icon("calendar"), n.into()))
            .collect(),
            FilterField::TimeInStatus => [1, 3, 7, 14, 30]
                .into_iter()
                .map(|d| {
                    let v = Val::Int(d);
                    let name = v.label(f, l);
                    (v, Lead::Icon("clock"), name)
                })
                .collect(),
            FilterField::Triage => vec![(
                Val::Text("in".into()),
                Lead::Icon("inbox"),
                i18n::t(i18n::MAC_LISTS_IN_TRIAGE).into(),
            )],
            FilterField::Estimate => {
                let scale = self.estimate_scale(self.current_team());
                let mut v: Vec<_> = scale
                    .values()
                    .iter()
                    .map(|e| (Val::Int(*e), Lead::Icon("target"), scale.long(*e)))
                    .collect();
                v.push((
                    Val::Unset,
                    Lead::Icon("target"),
                    i18n::t(i18n::MAC_LISTS_NO_ESTIMATE).into(),
                ));
                v
            }
            FilterField::Milestone => {
                let mut v: Vec<_> = l
                    .milestones
                    .iter()
                    .map(|(id, name)| (Val::Id(*id), Lead::Icon("diamond"), name.clone()))
                    .collect();
                v.sort_by_key(|x| x.2.to_lowercase());
                v.push((
                    Val::Unset,
                    Lead::Icon("diamond"),
                    i18n::t(i18n::MAC_LISTS_NO_MILESTONE).into(),
                ));
                v
            }
            FilterField::Delegate => {
                let mut agents: Vec<_> = l.users.values().filter(|u| u.is_agent).collect();
                agents.sort_by_key(|u| u.name.to_lowercase());
                let mut v: Vec<_> = agents
                    .into_iter()
                    .map(|u| {
                        let lead = Lead::Avatar(u.name.clone(), true);
                        (Val::Id(u.id), lead, u.name.clone())
                    })
                    .collect();
                v.push((
                    Val::Unset,
                    Lead::Icon("bot"),
                    i18n::t(i18n::MAC_LISTS_NOT_DELEGATED).into(),
                ));
                v
            }
            FilterField::Subscriber => {
                let me = Lead::Avatar(l.user_name(l.me), false);
                let mut users: Vec<_> = l.users.values().filter(|u| u.id != l.me).collect();
                users.sort_by_key(|u| (u.is_agent, u.name.to_lowercase()));
                std::iter::once((Val::Me, me, i18n::t(i18n::MAC_LISTS_ME).into()))
                    .chain(users.into_iter().map(|u| {
                        let lead = Lead::Avatar(u.name.clone(), u.is_agent);
                        (Val::Id(u.id), lead, u.name.clone())
                    }))
                    .collect()
            }
            FilterField::Relation => crate::data::RELATION_VALUES
                .into_iter()
                .map(|k| {
                    let v = Val::Text(k.into());
                    let name = v.label(f, l);
                    (v, Lead::Icon("link"), name)
                })
                .collect(),
            FilterField::Links => ["pull_request", "file", "none"]
                .into_iter()
                .map(|k| {
                    let v = Val::Text(k.into());
                    let name = v.label(f, l);
                    (v, Lead::Icon("paperclip"), name)
                })
                .collect(),
            FilterField::Created | FilterField::Completed => crate::data::DATE_VALUES
                .into_iter()
                .map(|(k, _)| {
                    let v = Val::Text(k.into());
                    let name = v.label(f, l);
                    (v, Lead::Icon("calendar"), name)
                })
                .collect(),
            FilterField::Title => vec![],
            FilterField::Team => l
                .teams
                .iter()
                .map(|t| (Val::Id(t.id), Lead::Icon("users"), t.name.clone()))
                .collect(),
        }
    }

    /// Issues of the current team that carry each value of `f` (shown right in the value list).
    pub(crate) fn filter_value_counts(&self, f: FilterField, cx: &App) -> Vec<usize> {
        let vals = self.filter_field_values(f, cx);
        let Some(team) = self.current_team() else {
            return vec![0; vals.len()];
        };
        if f.needs_facts() {
            self.refresh_filter_facts();
        }
        let l = self.lookup.clone();
        let today = today();
        self.sync.read(|c| {
            let clauses: Vec<Clause> = vals
                .iter()
                .map(|(v, _, _)| Clause::new(f, vec![v.clone()]))
                .collect();
            let mut n = vec![0usize; vals.len()];
            // Counts are per current team, except for the team field itself.
            let teams = match f {
                FilterField::Team => l.teams.iter().map(|t| t.id).collect(),
                _ => vec![team],
            };
            let rows = teams
                .into_iter()
                .flat_map(|t| c.pool.by_index(ModelKind::Issue, "team_id", t));
            for r in rows {
                if !matches!(r.get("archived_at"), Some(Value::Null)) {
                    continue;
                }
                for (i, cl) in clauses.iter().enumerate() {
                    if cl.test(r, &l, today) {
                        n[i] += 1;
                    }
                }
            }
            n
        })
    }
}
