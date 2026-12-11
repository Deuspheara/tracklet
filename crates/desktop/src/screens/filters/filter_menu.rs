//! Filter menu logic: entries per level, submenu opening, activation and hover.
//!
//! Owns: `menu_entries` (what each menu level lists) and what picking a row does.
//! Entry points: `menu_entries`, `activate_menu_entry`, `hover_menu_entry`, `open_submenu`.
//! Depends on: `super::state`, `super::entry`, `super::model_ops`, `menus` (context entries).
use super::*;
use crate::i18n;

impl Tracklet {
    // ------------------------------------------------------------------ entries
    /// The clause the open filter menu edits (`Value(i)`: chip i; `Filter`: first clause of the field).
    pub(crate) fn filter_target_clause(&self, m: &Menu, f: FilterField) -> Option<Clause> {
        match m.kind {
            MenuKind::Value(i) => self.chip_clauses().get(i).cloned(),
            _ => {
                let mut held = self.filter.clone();
                let group = match &self.fx.group_target {
                    Some(path) => held.group_or_new(path),
                    None => &mut held,
                };
                group.all_clauses().into_iter().find(|c| c.field == f)
            }
        }
    }

    pub(crate) fn menu_entries(&self, m: &Menu, level: usize, cx: &App) -> Vec<Entry> {
        match (&m.kind, level) {
            (MenuKind::Filter, 0) => self.filter_root_entries(m, cx),
            (MenuKind::Filter, _) | (MenuKind::Value(_), _) => match m.sub {
                Some(Sub::Field(f)) => self.filter_value_entries(m, f, cx),
                _ => vec![],
            },
            (MenuKind::Operator(i), _) => {
                let Some(c) = self.chip_clauses().get(*i).cloned() else {
                    return vec![];
                };
                c.field
                    .ops()
                    .iter()
                    .map(|op| {
                        let n = if matches!(op, Op::Is | Op::IsNot) {
                            1
                        } else {
                            2
                        };
                        Entry::new(op.label(c.field, n), Act::Op(*i, *op)).mark(*op == c.op)
                    })
                    .collect()
            }
            (MenuKind::Ctx { targets, .. }, _) => self.context_menu_entries(targets, level, m, cx),
            _ => vec![],
        }
    }

    pub(crate) fn filter_root_entries(&self, m: &Menu, cx: &App) -> Vec<Entry> {
        let q = m.q[0].to_lowercase();
        let mut v = vec![];
        for f in FilterField::ALL {
            if q.is_empty() || f.name().to_lowercase().contains(&q) {
                v.push(
                    Entry::new(f.name(), Act::Open(Sub::Field(f)))
                        .lead(Lead::Icon(f.icon()))
                        .caret(),
                );
            }
        }
        if self.fx.group_target.is_some() {
            v.insert(
                0,
                Entry::header(i18n::t(i18n::MAC_LISTS_ADDING_TO_AFILTER_GROUP)),
            );
        } else if q.is_empty()
            || "add filter group".contains(&q)
            || i18n::t(i18n::MAC_LISTS_ADD_FILTER_GROUP)
                .to_lowercase()
                .contains(&q)
        {
            let path = vec![self.filter.groups.len()];
            v.push(
                Entry::new(
                    i18n::t(i18n::MAC_LISTS_ADD_FILTER_GROUP),
                    Act::NewGroup(path),
                )
                .lead(Lead::Icon("layers")),
            );
        }
        if !q.is_empty() {
            // Values of every field that match the search.
            for f in FilterField::ALL {
                if f == FilterField::Title {
                    continue;
                }
                let cur = self.filter_target_clause(m, f);
                for (val, lead, label) in self.filter_field_values(f, cx) {
                    if label.to_lowercase().contains(&q) {
                        let on = cur.as_ref().is_some_and(|c| c.vals.contains(&val));
                        let mut e =
                            Entry::new(format!("{}: {}", f.name(), label), Act::Value(f, val))
                                .lead(lead);
                        e.check = Some(on);
                        v.push(e);
                    }
                }
            }
        }
        v
    }

    pub(crate) fn filter_value_entries(&self, m: &Menu, f: FilterField, cx: &App) -> Vec<Entry> {
        if f == FilterField::Title {
            let q = m.q[1].trim().to_string();
            return if q.is_empty() {
                vec![Entry::header(i18n::t(
                    i18n::MAC_LISTS_TYPE_TO_SEARCH_TITLES,
                ))]
            } else {
                vec![
                    Entry::new(
                        i18n::fill(i18n::t(i18n::MAC_LISTS_TITLE_CONTAINS), "q", &q),
                        Act::Value(f, Val::Text(q)),
                    )
                    .lead(Lead::Icon("search")),
                ]
            };
        }
        let cur = self.filter_target_clause(m, f);
        let q = m.q[1].to_lowercase();
        // A typed date is a value of the date filters.
        if matches!(f, FilterField::Created | FilterField::Completed)
            && crate::data::parse_iso_day(&q).is_some()
        {
            let value = Val::Text(q.clone());
            return vec![Entry::new(q, Act::Value(f, value)).lead(Lead::Icon("calendar"))];
        }
        self.filter_field_values(f, cx)
            .into_iter()
            .enumerate()
            .filter(|(_, (_, _, label))| q.is_empty() || label.to_lowercase().contains(&q))
            .map(|(i, (val, lead, label))| {
                let on = cur.as_ref().is_some_and(|c| c.vals.contains(&val));
                let mut e = Entry::new(label, Act::Value(f, val)).lead(lead).check(on);
                if let Some(n) = m.counts.get(i) {
                    e.hint = Hint::Count(*n);
                }
                e
            })
            .collect()
    }

    // ------------------------------------------------------------------ activation
    #[allow(dead_code)]
    pub(crate) fn menu_entry_at(&self, level: usize, cx: &App) -> Option<Entry> {
        let m = self.fx.menu.as_ref()?;
        self.menu_entries(m, level, cx).get(m.sel[level]).cloned()
    }

    pub(crate) fn open_submenu(&mut self, sub: Sub, focus: bool, cx: &mut Context<Self>) {
        let counts = match sub {
            Sub::Field(f) => self.filter_value_counts(f, cx),
            _ => vec![],
        };
        if let Some(m) = &mut self.fx.menu {
            if m.sub != Some(sub) {
                m.q[1].clear();
                m.sel[1] = 0;
            }
            m.sub = Some(sub);
            m.counts = counts;
            if focus {
                m.level = 1;
            }
        }
        cx.notify();
    }

    pub(crate) fn activate_menu_entry(
        &mut self,
        act: Act,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match act {
            Act::Noop => {}
            Act::Close => self.close_menu(window, cx),
            Act::Open(s) => self.open_submenu(s, true, cx),
            Act::Value(f, v) => {
                let Some(m) = self.fx.menu.clone() else {
                    return;
                };
                let value_menu = if let MenuKind::Value(i) = m.kind {
                    Some(i)
                } else {
                    None
                };
                match value_menu {
                    Some(i) => self.edit_chip(
                        i,
                        |clauses, j| {
                            if let Some(c) = clauses.get_mut(j) {
                                c.toggle(v);
                            }
                        },
                        cx,
                    ),
                    None => {
                        let target = self.fx.group_target.clone();
                        self.edit_filter(
                            |flt| {
                                let into = match &target {
                                    Some(path) => flt.group_or_new(path),
                                    None => flt,
                                };
                                match into.clauses.iter_mut().find(|c| c.field == f) {
                                    Some(c) if f == FilterField::Title => c.vals = vec![v],
                                    Some(c) => c.toggle(v),
                                    None => into.clauses.push(Clause::new(f, vec![v])),
                                }
                            },
                            cx,
                        )
                    }
                }
                if f == FilterField::Title {
                    self.close_menu(window, cx);
                }
            }
            Act::NewGroup(path) => {
                self.fx.group_target = Some(path);
                if let Some(m) = &mut self.fx.menu {
                    m.q[0].clear();
                    m.sel = [0, 0];
                    m.sub = None;
                    m.level = 0;
                }
                cx.notify();
            }
            Act::Op(i, op) => {
                self.edit_chip(
                    i,
                    |clauses, j| {
                        if let Some(c) = clauses.get_mut(j) {
                            c.op = op;
                        }
                    },
                    cx,
                );
                self.close_menu(window, cx);
            }
            Act::Ctx(a) => self.run_context_action(a, window, cx),
            Act::DeleteConfirmed => self.delete_confirmed_issues(window, cx),
        }
    }

    /// The pointer is on row `i`. While it crosses sibling rows on its way into the open
    /// submenu, a row only counts if the pointer rests there.
    pub(crate) fn hover_menu_entry(
        &mut self,
        level: usize,
        i: usize,
        at: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let from = self.fx.pointer.replace(at);
        self.fx.aim = None;
        let crossing = level == 0
            && self.fx.menu.as_ref().is_some_and(|m| {
                let id = match m.sub {
                    Some(Sub::Field(_)) => "fx-sub-field",
                    Some(_) => "fx-sub",
                    None => return false,
                };
                !m.solo
                    && m.sel[0] != i
                    && from
                        .zip(ui::popover_bounds_of(cx, id))
                        .is_some_and(|(from, sub)| ui::heading_to(from, at, sub))
            });
        if !crossing {
            return self.take_menu_entry(level, i, cx);
        }
        self.fx.aim = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ui::motion::AIM_REST).await;
            let _ = this.update(cx, |t, cx| t.take_menu_entry(level, i, cx));
        }));
    }

    /// Move the cursor to row `i` of `level`, opening or closing the submenu with it.
    fn take_menu_entry(&mut self, level: usize, i: usize, cx: &mut Context<Self>) {
        let Some(m) = self.fx.menu.as_ref() else {
            return;
        };
        // A menu opens with its cursor on the first row: pointing there still opens its submenu.
        let unopened = level == 0 && m.sub.is_none();
        if m.sel[level] == i && !m.kbd && !unopened {
            return;
        }
        let entries = self.menu_entries(m, level, cx);
        let Some(e) = entries.get(i).cloned() else {
            return;
        };
        if let Some(m) = &mut self.fx.menu {
            m.sel[level] = i;
            m.kbd = false;
        }
        if level == 0 {
            match e.act {
                Act::Open(s) => self.open_submenu(s, false, cx),
                _ => {
                    if let Some(m) = &mut self.fx.menu
                        && !m.solo
                    {
                        m.sub = None;
                    }
                }
            }
        }
        cx.notify();
    }
}
