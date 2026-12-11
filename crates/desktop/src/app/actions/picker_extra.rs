//! Pickers beyond plain option lists: issue search (parent, relations), relation type step, date picker.
//!
//! Owns: `Tracklet::issue_search_opts`, `refilter_special_picker`, `advance_relation_picker`,
//! `move_date_cursor`, `apply_date_picker`.
//! Entry points: called from `picker.rs` (`open_picker`, `refilter_picker`, `apply_picker`) and the date popover.
//! Not allowed: rendering.
use crate::app::date_parse::{add_months, parse_date};
use crate::app::{EstimateScale, Opt, PickerKind, RelKind, Tracklet, focus_input};
use crate::data::*;
use crate::i18n;
use gpui::{Context, Window};
use model::*;
use sync_client::LocalStore;
use uuid::Uuid;

impl Tracklet {
    /// Estimate scale in force for a team: `TRACKLET_ESTIMATE_SCALE` if set, else the team's
    /// setting (Settings > Teams), else Fibonacci.
    pub(crate) fn estimate_scale(&self, team: Option<Uuid>) -> EstimateScale {
        EstimateScale::from_env()
            .or_else(|| team.map(|t| self.team_estimate_setting(t)))
            .unwrap_or_default()
    }

    /// The scale stored for `team` (ignores the environment override).
    pub(crate) fn team_estimate_setting(&self, team: Uuid) -> EstimateScale {
        let id = team_estimate_id(team);
        let row = self.sync.read(|c| {
            c.pool
                .get(ModelKind::TeamEstimate, id)
                .map(|r| r.int("scale"))
        });
        row.map_or_else(EstimateScale::default, EstimateScale::from_model)
    }

    /// Options for the issue-search pickers: recent issues of the team when `q` is empty, else FTS
    /// hits plus identifier matches. `issue` and (for parents) its descendants are left out.
    pub(crate) fn issue_search_opts(
        &mut self,
        issue: Uuid,
        q: &str,
        with_none: bool,
        _cx: &mut Context<Self>,
    ) -> Vec<Opt> {
        let q = q.trim().to_lowercase();
        let l = self.lookup.clone();
        let parents: std::collections::HashMap<Uuid, Uuid> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .filter_map(|r| r.id_field("parent_id").map(|p| (r.id, p)))
                .collect()
        });
        let cur_parent = parents.get(&issue).copied();
        let mut ids: Vec<Uuid> = vec![];
        if q.is_empty() {
            let team = self.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, issue)
                    .and_then(|r| r.id_field("team_id"))
            });
            let mut rows: Vec<(String, Uuid)> = self.sync.read(|c| {
                c.pool
                    .all(ModelKind::Issue)
                    .filter(|r| team.is_none_or(|t| r.id_field("team_id") == Some(t)))
                    .filter(|r| r.get("archived_at").is_none_or(Value::is_null))
                    .map(|r| (r.str("sort_key").to_string(), r.id))
                    .collect()
            });
            rows.sort();
            ids.extend(rows.into_iter().take(30).map(|r| r.1));
        } else {
            if q.len() >= 2 {
                let mut store = self.store.clone();
                if let Ok(found) = store.search(&q, 15) {
                    ids.extend(found);
                }
            }
            let by_ident: Vec<Uuid> = self.sync.read(|c| {
                c.pool
                    .all(ModelKind::Issue)
                    .filter(|r| l.identifier(r).to_lowercase().contains(&q))
                    .map(|r| r.id)
                    .take(15)
                    .collect()
            });
            for i in by_ident {
                if !ids.contains(&i) {
                    ids.push(i);
                }
            }
        }
        let mut out = vec![];
        if with_none && q.is_empty() {
            out.push(Opt {
                label: i18n::t(i18n::MAC_APP_NO_PARENT).into(),
                value: Value::Null,
                kind: -1,
                color: None,
                active: cur_parent.is_none(),
                toggle: None,
            });
        }
        out.extend(self.sync.read(|c| {
            ids.iter()
                .filter(|i| **i != issue)
                .filter(|i| !with_none || !super::issue_ops::would_cycle(&parents, issue, **i))
                .filter_map(|i| live_issue(&c.pool, *i))
                .map(|r| {
                    let st = r.id_field("state_id").and_then(|s| l.states.get(&s));
                    Opt {
                        label: format!("{}  {}", l.identifier(r), r.str("title")),
                        value: Value::Id(r.id),
                        kind: st.map_or(1, |s| s.kind),
                        color: st.map(|s| s.color),
                        active: with_none && cur_parent == Some(r.id),
                        toggle: None,
                    }
                })
                .collect::<Vec<_>>()
        }));
        out
    }

    /// Re-run the search / date parse for the pickers that are not plain filters. True when handled.
    pub(in crate::app) fn refilter_special_picker(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(p) = &self.picker else { return false };
        let (kind, targets, text) = (
            p.kind.clone(),
            p.targets.clone(),
            p.input.read(cx).text().to_string(),
        );
        match kind {
            PickerKind::Due => {
                if let Some(d) = parse_date(&text, today())
                    && let Some(p) = &mut self.picker
                    && let Some(du) = &mut p.date
                {
                    du.cursor = d;
                }
                cx.notify();
                true
            }
            PickerKind::Parent | PickerKind::Relation(_) => {
                let issue = targets.first().copied().unwrap_or_default();
                let opts =
                    self.issue_search_opts(issue, &text, matches!(kind, PickerKind::Parent), cx);
                if let Some(p) = &mut self.picker {
                    p.all = opts.clone();
                    p.shown = opts;
                    p.sel = 0;
                }
                cx.notify();
                true
            }
            _ => false,
        }
    }

    /// Relation type chosen: swap the picker for the issue search of that relation.
    pub(in crate::app) fn advance_relation_picker(
        &mut self,
        kind: RelKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (in_palette, anchor) = self
            .picker
            .as_ref()
            .map_or((false, None), |p| (p.in_palette, p.anchor));
        self.picker = None;
        self.open_picker(PickerKind::Relation(kind), window, cx);
        if let Some(p) = &mut self.picker {
            p.in_palette = in_palette;
            if in_palette {
                p.anchor = None;
            } else if p.anchor.is_none() {
                p.anchor = anchor;
            }
            focus_input(&p.input, window, cx);
        }
    }

    /// Move the date cursor by whole days and/or months (the visible month follows).
    pub(crate) fn move_date_cursor(&mut self, days: i64, months: i64, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.picker
            && let Some(du) = &mut p.date
        {
            let mut d = du.cursor + days;
            if months != 0 {
                d = add_months(d, months);
            }
            du.cursor = d;
            cx.notify();
        }
    }

    /// Apply `day` (clicked), else the typed date, else the cursor. `Some(None)`-style clearing goes
    /// through [`Self::clear_date_picker`].
    pub(crate) fn apply_date_picker(
        &mut self,
        day: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = &self.picker else { return };
        let text = p.input.read(cx).text().to_string();
        let typed = parse_date(&text, today());
        if day.is_none() && !text.trim().is_empty() && typed.is_none() {
            return;
        }
        let Some(d) = day.or(typed).or(p.date.as_ref().map(|d| d.cursor)) else {
            return;
        };
        self.finish_date_picker(Some(d), window, cx);
    }

    /// Remove the due date.
    pub(crate) fn clear_date_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_date_picker(None, window, cx);
    }

    fn finish_date_picker(&mut self, d: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.picker else { return };
        let (for_create, targets) = (p.for_create, p.targets.clone());
        if for_create {
            if let Some(c) = &mut self.create {
                c.due = d;
            }
            return self.close_picker(window, cx);
        }
        self.set_due_date(&targets, d, cx);
        self.multi.clear();
        self.close_overlay(window, cx);
    }
}
