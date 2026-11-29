//! Insights mutations: open and close, choose what to analyse, keep the facts current, drive the
//! table cursor and turn a click on a value into a filter chip.
//!
//! Owns: `impl Tracklet` methods of the panel. Entry points: `toggle_insights`,
//! `refresh_insights`, `invalidate_insights`, `insights_drill`.
//! Not allowed: rendering; changing issues (insights only reads them and edits the filter).
use super::*;
use crate::data::insights::{Config, Dimension, Fact, Key, Measure, aggregate, collect, trend};
use std::sync::Arc;
use web_time::Instant;

/// Whether `c` selects exactly what `want` (a single-value chip) selects.
fn same_selection(c: &Clause, want: &Clause, me: Uuid) -> bool {
    let norm = |v: &Val| match v {
        Val::Me => Val::Id(me),
        v => v.clone(),
    };
    c.field == want.field
        && matches!(c.op, Op::Is | Op::Any | Op::All)
        && c.vals.len() == 1
        && want.vals.len() == 1
        && norm(&c.vals[0]) == norm(&want.vals[0])
}

fn chip(dim: Dimension, key: Key) -> Clause {
    Clause::new(dim.field(), vec![key.val()])
}

impl Tracklet {
    /// Whether the page showing has an insights panel: a list or board of issues.
    pub(crate) fn insights_available(&self) -> bool {
        self.detail.is_none()
            && self.lists_issues()
            && !(self.view == View::MyIssues && self.my_ui.tab == MyTab::Activity)
    }

    /// Whether the panel is on screen (its page rail, if any, makes way).
    pub(crate) fn insights_showing(&self) -> bool {
        self.insights.open && self.insights_available()
    }

    /// Open or close the panel; `focus` puts the keyboard on its table when it opens.
    pub(crate) fn toggle_insights(
        &mut self,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.insights_available() {
            return;
        }
        if self.insights.open {
            return self.close_insights(window, cx);
        }
        self.insights.open = true;
        self.insights.closed_at = None;
        self.insights.menu = None;
        self.insights.cursor = None;
        // A failed history request is tried again.
        self.insights.wanted.clear();
        self.invalidate_insights();
        if focus {
            let table = self.insights.focus.clone();
            window.focus(&table, cx);
        }
        cx.notify();
    }

    /// Close the panel and give the keyboard back to the list.
    pub(crate) fn close_insights(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.insights.open = false;
        self.insights.closed_at = Some(Instant::now());
        self.insights.menu = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The analysed issues may have changed: collect them again when next drawn.
    pub(crate) fn invalidate_insights(&mut self) {
        self.insights.epoch += 1;
    }

    fn reset_insights_cursor(&mut self) {
        self.insights.cursor = None;
        self.insights.expanded = None;
        self.insights.menu = None;
        self.insights.scroll.set_offset(gpui::Point::default());
    }

    pub(crate) fn set_insights_tab(&mut self, tab: InsightsTab, cx: &mut Context<Self>) {
        if self.insights.tab != tab {
            self.insights.tab = tab;
            self.reset_insights_cursor();
        }
        cx.notify();
    }

    pub(crate) fn set_insights_config(
        &mut self,
        f: impl FnOnce(&mut Config),
        cx: &mut Context<Self>,
    ) {
        f(&mut self.insights.config);
        if self.insights.config.segment == Some(self.insights.config.slice) {
            self.insights.config.segment = None;
        }
        self.reset_insights_cursor();
        cx.notify();
    }

    pub(crate) fn set_insights_measure(&mut self, m: Measure, cx: &mut Context<Self>) {
        self.set_insights_config(|c| c.measure = m, cx);
    }

    /// Open (or close) the menu of one selector.
    pub(crate) fn choose_insights(&mut self, c: Choice, cx: &mut Context<Self>) {
        let segment_off = c == Choice::Segment && self.insights.config.measure.is_duration();
        if self.insights.tab == InsightsTab::Breakdown && !segment_off {
            self.insights.menu = (self.insights.menu != Some(c)).then_some(c);
            cx.notify();
        }
    }

    /// Collect the facts of the current view if what is held is out of date. Small views are
    /// read at once; large ones on a background thread while the previous result stays up.
    pub(crate) fn refresh_insights(&mut self, cx: &mut Context<Self>) {
        let stamp = Stamp {
            view: self.view.clone(),
            epoch: self.insights.epoch,
            history: self.insights.needs_history(),
        };
        let current = self.insights.snapshot.as_ref().is_some_and(|s| {
            s.stamp.view == stamp.view
                && s.stamp.epoch == stamp.epoch
                && (s.stamp.history || !stamp.history)
        });
        if current || self.insights.computing {
            return;
        }
        let ids = self.query.ids().to_vec();
        let (sync, lookup) = (self.sync.clone(), self.lookup.clone());
        let asked = stamp.history.then(|| self.insights.wanted.clone());
        // Reading the pool, and asking for the history of completed issues that lack dates.
        let work = move || {
            let facts = sync.read(|c| collect(c, &ids, &lookup));
            let mut new = vec![];
            if let Some(asked) = asked {
                new = facts
                    .iter()
                    .filter(|f| f.kind == STATE_DONE && f.done.is_none() && !asked.contains(&f.id))
                    .map(|f| f.id)
                    .collect();
                for id in &new {
                    sync.want(ModelKind::IssueHistory, "issue_id", *id);
                }
            }
            (facts, new)
        };
        if self.query.len() <= INLINE_LIMIT {
            let (facts, new) = work();
            self.install_insights(stamp, facts, new);
            return;
        }
        self.insights.computing = true;
        cx.spawn(async move |this, cx| {
            let (facts, new) = cx.background_spawn(async move { work() }).await;
            this.update(cx, |t, cx| {
                t.insights.computing = false;
                t.install_insights(stamp, facts, new);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn install_insights(&mut self, stamp: Stamp, facts: Vec<Fact>, asked: Vec<Uuid>) {
        self.insights.wanted.extend(asked);
        let serial = self.insights.snapshot.as_ref().map_or(0, |s| s.serial) + 1;
        self.insights.snapshot = Some(Snapshot {
            stamp,
            serial,
            facts: Arc::new(facts),
        });
    }

    /// The breakdown and series of the current view (`None` while they are first collected).
    pub(crate) fn insights_derived(&mut self) -> Option<Derived> {
        let snap = self
            .insights
            .snapshot
            .as_ref()
            .filter(|s| s.stamp.view == self.view)?;
        let (config, today) = (self.insights.config, today());
        let fresh = self
            .insights
            .derived
            .as_ref()
            .is_some_and(|d| d.serial == snap.serial && d.config == config && d.today == today);
        if !fresh {
            self.insights.derived = Some(Derived {
                serial: snap.serial,
                config,
                today,
                report: Arc::new(aggregate(&snap.facts, &config, &self.lookup)),
                trend: Arc::new(trend(&snap.facts, today)),
            });
        }
        self.insights.derived.clone()
    }

    /// Whether the filter bar already narrows the view to exactly `key` of `dim`.
    pub(crate) fn insights_selected(&self, dim: Dimension, key: Key) -> bool {
        let want = chip(dim, key);
        self.filter
            .all_clauses()
            .iter()
            .any(|c| same_selection(c, &want, self.me))
    }

    /// A click on a value (or a value and a segment): narrow the view to it, or, when it
    /// already is, go back to what the filter said before.
    pub(crate) fn insights_drill(&mut self, picks: &[(Dimension, Key)], cx: &mut Context<Self>) {
        self.filter.migrate();
        if self.filter.any && self.filter.clauses.len() > 1 {
            self.toasts.push((
                "Set the filters to \u{201c}match all\u{201d} to filter from a chart".into(),
                Instant::now(),
            ));
            cx.notify();
            return;
        }
        self.filter.any = false;
        let me = self.me;
        let undo = picks.iter().all(|(d, k)| self.insights_selected(*d, *k));
        for (dim, key) in picks {
            let want = chip(*dim, *key);
            // The chips of this field give way; a chip the panel made hands on what it replaced.
            let (old, kept): (Vec<Clause>, Vec<Clause>) = std::mem::take(&mut self.filter.clauses)
                .into_iter()
                .partition(|c| c.field == want.field);
            self.filter.clauses = kept;
            let made = old.iter().find_map(|c| {
                self.insights
                    .drilled
                    .iter()
                    .position(|d| d.made.field == c.field && same_selection(c, &d.made, me))
            });
            let before = made.map(|i| self.insights.drilled.remove(i).replaced);
            if undo {
                self.filter.clauses.extend(before.unwrap_or_default());
            } else {
                self.filter.clauses.push(want.clone());
                self.insights.drilled.push(Drilled {
                    made: want,
                    replaced: before.unwrap_or(old),
                });
            }
        }
        // The overview of a project lists no issues: show what the chart now stands for.
        if matches!(self.view, View::Project(_)) {
            self.proj.tab = DetailTab::Issues;
        }
        self.insights.cursor = None;
        self.apply_filter_change(cx);
    }

    // ------------------------------------------------------------------ table keyboard

    /// Number of keyboard stops of the table showing.
    fn insights_line_count(&mut self) -> usize {
        let Some(d) = self.insights_derived() else {
            return 0;
        };
        match self.insights.tab {
            InsightsTab::Breakdown => lines(&d.report, self.insights.expanded).len(),
            InsightsTab::Trend => d.trend.periods.len(),
        }
    }

    fn set_insights_cursor(&mut self, at: usize, cx: &mut Context<Self>) {
        self.insights.cursor = Some(at);
        self.insights
            .scroll
            .scroll_to_item(self.insights.first_line + at);
        cx.notify();
    }

    /// Move the cursor by `delta` rows (it starts at the matching end).
    pub(crate) fn insights_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.insights_line_count();
        if n == 0 {
            return;
        }
        let at = match self.insights.cursor {
            Some(c) => (c as isize + delta).clamp(0, n as isize - 1) as usize,
            None if delta < 0 => n - 1,
            None => 0,
        };
        self.set_insights_cursor(at, cx);
    }

    pub(crate) fn insights_edge(&mut self, last: bool, cx: &mut Context<Self>) {
        let n = self.insights_line_count();
        if n > 0 {
            self.set_insights_cursor(if last { n - 1 } else { 0 }, cx);
        }
    }

    /// List (or fold) the segments of the bucket under the cursor.
    pub(crate) fn insights_expand(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.insights.tab != InsightsTab::Breakdown {
            return;
        }
        let (Some(d), Some(at)) = (self.insights_derived(), self.insights.cursor) else {
            return;
        };
        let Some(line) = lines(&d.report, self.insights.expanded).get(at).copied() else {
            return;
        };
        let bucket = &d.report.buckets[line.bucket];
        self.set_insights_expanded((open && !bucket.parts.is_empty()).then_some(bucket.key), cx);
    }

    /// Expand `key` (or fold), keeping the cursor on its bucket.
    pub(crate) fn set_insights_expanded(&mut self, key: Option<Key>, cx: &mut Context<Self>) {
        let Some(d) = self.insights_derived() else {
            return;
        };
        let on = self.insights.cursor.and_then(|at| {
            lines(&d.report, self.insights.expanded)
                .get(at)
                .map(|l| l.bucket)
        });
        self.insights.expanded = key;
        if let Some(bucket) = on {
            self.insights.cursor = lines(&d.report, key)
                .iter()
                .position(|l| l.bucket == bucket && l.part.is_none());
        }
        cx.notify();
    }

    /// Filter the view to the row under the cursor.
    pub(crate) fn insights_activate(&mut self, cx: &mut Context<Self>) {
        if self.insights.tab != InsightsTab::Breakdown {
            return;
        }
        let (Some(d), Some(at)) = (self.insights_derived(), self.insights.cursor) else {
            return;
        };
        let Some(line) = lines(&d.report, self.insights.expanded).get(at).copied() else {
            return;
        };
        self.insights_pick(&d, line, cx);
        // The rows changed under the cursor: keep it on the first, which is the picked value.
        self.insights.cursor = Some(0);
    }

    /// Filter to what a table line (or chart mark) stands for.
    pub(crate) fn insights_pick(&mut self, d: &Derived, line: Line, cx: &mut Context<Self>) {
        let Some(bucket) = d.report.buckets.get(line.bucket) else {
            return;
        };
        let mut picks = vec![(d.config.slice, bucket.key)];
        if let (Some(p), Some(seg)) = (line.part, d.config.effective_segment())
            && let Some(part) = bucket.parts.get(p)
        {
            picks.push((seg, part.key));
        }
        self.insights_drill(&picks, cx);
    }
}
