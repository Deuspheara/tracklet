//! Insights panel state: what is open and chosen, the collected facts and what was derived
//! from them.
//!
//! Owns: `InsightsState`, `InsightsTab`, `Choice`, `Line`, `Snapshot`, `Derived`, `Drilled`,
//! `ColourSlots`.
//! Entry points: `InsightsState::new`, `lines`, `ColourSlots::assign`.
//! Not allowed: rendering or mutation of the workspace.
use crate::data::insights::{Config, Dimension, Fact, Key, Report, Trend};
use crate::data::{Clause, View};
use gpui::{App, FocusHandle, ScrollHandle};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ui::CHART_SERIES;
use uuid::Uuid;
use web_time::Instant;

/// Views up to this many issues are analysed in the frame that shows them; larger ones on a
/// background thread.
pub const INLINE_LIMIT: usize = 1_500;

/// Which analysis shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum InsightsTab {
    #[default]
    Breakdown,
    /// Created vs completed over time.
    Trend,
}

/// Which of the three selectors has its menu open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Measure,
    Slice,
    Segment,
}

/// What the collected facts were collected for.
#[derive(Clone, PartialEq, Debug)]
pub struct Stamp {
    pub view: View,
    /// `InsightsState::epoch` at collection.
    pub epoch: u64,
    /// Whether completion history was asked for.
    pub history: bool,
}

/// The facts of one view at one moment.
#[derive(Clone)]
pub struct Snapshot {
    pub stamp: Stamp,
    /// Increases with every collection: derived values are cached against it.
    pub serial: u64,
    pub facts: Arc<Vec<Fact>>,
}

/// What the panel draws, derived from a snapshot and cached.
#[derive(Clone)]
pub struct Derived {
    pub serial: u64,
    pub config: Config,
    pub today: i64,
    pub report: Arc<Report>,
    pub trend: Arc<Trend>,
}

/// A filter chip made by a click in the panel, with the chips of that field it replaced.
#[derive(Clone, Debug)]
pub struct Drilled {
    pub made: Clause,
    pub replaced: Vec<Clause>,
}

/// One keyboard stop of the table: a bucket, or one segment of the expanded bucket.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Line {
    pub bucket: usize,
    pub part: Option<usize>,
}

/// Which series colour each segment value wears. A value keeps its slot while it stays on
/// screen, so filtering never repaints the survivors.
#[derive(Default, Debug)]
pub struct ColourSlots(HashMap<Dimension, HashMap<Key, usize>>);

impl ColourSlots {
    /// Slots of `keys` (largest first). Keys beyond the palette get none ("Other").
    pub fn assign(&mut self, dim: Dimension, keys: &[Key]) -> HashMap<Key, usize> {
        let memory = self.0.entry(dim).or_default();
        let mut taken = [false; CHART_SERIES];
        let mut out = HashMap::new();
        let named: Vec<Key> = keys.iter().copied().filter(|k| *k != Key::Unset).collect();
        let shown = &named[..named.len().min(CHART_SERIES)];
        for k in shown {
            if let Some(&slot) = memory.get(k)
                && !taken[slot]
            {
                taken[slot] = true;
                out.insert(*k, slot);
            }
        }
        for k in shown {
            if !out.contains_key(k)
                && let Some(slot) = taken.iter().position(|t| !t)
            {
                taken[slot] = true;
                out.insert(*k, slot);
            }
        }
        memory.extend(out.iter().map(|(k, v)| (*k, *v)));
        out
    }
}

/// The table's keyboard stops, in order.
pub fn lines(report: &Report, expanded: Option<Key>) -> Vec<Line> {
    let mut v = vec![];
    for (bucket, b) in report.buckets.iter().enumerate() {
        v.push(Line { bucket, part: None });
        if expanded == Some(b.key) {
            v.extend((0..b.parts.len()).map(|p| Line {
                bucket,
                part: Some(p),
            }));
        }
    }
    v
}

/// Everything the panel remembers (lives in `Tracklet::insights`).
pub struct InsightsState {
    pub open: bool,
    /// When the panel was last closed: its content is built while it slides shut.
    pub closed_at: Option<Instant>,
    pub tab: InsightsTab,
    pub config: Config,
    /// Focus of the table (arrow keys move its cursor).
    pub focus: FocusHandle,
    /// Focus scope of the whole panel (its controls and the table).
    pub panel: FocusHandle,
    /// Position of the first table line among the scrolling children, set while drawing.
    pub first_line: usize,
    /// Keyboard cursor: an index into `lines` (breakdown) or into the periods, newest first.
    pub cursor: Option<usize>,
    /// The bucket whose segments are listed.
    pub expanded: Option<Key>,
    pub menu: Option<Choice>,
    pub scroll: ScrollHandle,
    /// Bumped whenever the analysed issues may have changed.
    pub epoch: u64,
    pub snapshot: Option<Snapshot>,
    pub computing: bool,
    pub derived: Option<Derived>,
    pub colours: ColourSlots,
    pub drilled: Vec<Drilled>,
    /// Issues whose history was already asked for since the panel opened.
    pub wanted: HashSet<Uuid>,
}

impl InsightsState {
    pub fn new(cx: &mut App) -> Self {
        InsightsState {
            open: false,
            closed_at: None,
            tab: Default::default(),
            config: Default::default(),
            focus: cx.focus_handle().tab_stop(true),
            panel: cx.focus_handle(),
            first_line: 0,
            cursor: None,
            expanded: None,
            menu: None,
            scroll: ScrollHandle::new(),
            epoch: 0,
            snapshot: None,
            computing: false,
            derived: None,
            colours: Default::default(),
            drilled: vec![],
            wanted: Default::default(),
        }
    }

    /// Whether completion dates matter to what is showing.
    pub fn needs_history(&self) -> bool {
        self.tab == InsightsTab::Trend || self.config.measure.is_duration()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(n: u128) -> Key {
        Key::Id(Uuid::from_u128(n))
    }

    #[test]
    fn survivors_keep_their_colour_and_overflow_has_none() {
        let mut c = ColourSlots::default();
        let first = c.assign(Dimension::Assignee, &[k(1), k(2), k(3), Key::Unset]);
        assert_eq!((first[&k(1)], first[&k(2)], first[&k(3)]), (0, 1, 2));
        assert!(!first.contains_key(&Key::Unset));
        let filtered = c.assign(Dimension::Assignee, &[k(3), k(2)]);
        assert_eq!((filtered[&k(2)], filtered[&k(3)]), (1, 2));
        let many: Vec<Key> = (10..30).map(k).collect();
        let wide = c.assign(Dimension::Assignee, &many);
        assert_eq!(wide.len(), CHART_SERIES);
        let mut slots: Vec<usize> = wide.values().copied().collect();
        slots.sort_unstable();
        assert_eq!(slots, (0..CHART_SERIES).collect::<Vec<_>>(), "no sharing");
    }
}
