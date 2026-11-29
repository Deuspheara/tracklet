//! The breakdown: issues grouped by one dimension, measured, optionally segmented by a second.
//!
//! Owns: `Part`, `Bucket`, `Report`, `aggregate`. Orders: statuses by workflow, priorities from
//! urgent to none, cycles by start date, everything else largest first; "unset" comes last.
//! Entry points: `aggregate(facts, config, lookup)`.
//! Not allowed: gpui or state.
use super::{Config, Dimension, Fact, Key, Measure};
use crate::data::Lookup;
use std::collections::HashMap;

/// Milliseconds per day, as a float for duration values.
const DAY_MS: f64 = 86_400_000.;

/// One segment of a bucket.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub key: Key,
    pub value: f64,
    pub issues: usize,
}

/// One value of the slice dimension.
#[derive(Clone, Debug, PartialEq)]
pub struct Bucket {
    pub key: Key,
    /// `None`: a duration with no issue carrying dates.
    pub value: Option<f64>,
    pub issues: usize,
    /// Issues that contributed to `value`.
    pub samples: usize,
    /// Segments in display order (empty without a segment).
    pub parts: Vec<Part>,
}

/// The breakdown of a set of issues.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub buckets: Vec<Bucket>,
    /// Over all issues (each counted once, whatever the number of its labels).
    pub total: Option<f64>,
    pub issues: usize,
    pub samples: usize,
    /// Segment values present, largest first (series colours are handed out in this order).
    pub segments: Vec<Key>,
}

/// The keys of `f` along `dim` (an issue with several labels has several).
fn keys(f: &Fact, dim: Dimension, out: &mut Vec<Key>) {
    out.clear();
    let one = |v: Option<uuid::Uuid>| v.map_or(Key::Unset, Key::Id);
    match dim {
        Dimension::Status => out.push(Key::Num(f.kind)),
        Dimension::Priority => out.push(Key::Num(f.priority)),
        Dimension::Assignee => out.push(one(f.assignee)),
        Dimension::Project => out.push(one(f.project)),
        Dimension::Cycle => out.push(one(f.cycle)),
        Dimension::Team => out.push(one(f.team)),
        Dimension::Label if f.labels.is_empty() => out.push(Key::Unset),
        Dimension::Label => out.extend(f.labels.iter().map(|l| Key::Id(*l))),
    }
}

/// What one issue contributes: `None` when it lacks the measured data.
fn sample(f: &Fact, m: Measure) -> Option<f64> {
    match m {
        Measure::Count => Some(1.),
        Measure::Estimate => f.estimate.map(|e| e as f64),
        Measure::LeadTime => f.done.map(|d| (d - f.created).max(0) as f64 / DAY_MS),
        Measure::CycleTime => f
            .done
            .zip(f.started)
            .map(|(d, s)| (d - s).max(0) as f64 / DAY_MS),
    }
}

/// The middle value (mean of the two middle ones).
pub fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2.
    })
}

#[derive(Default)]
struct Tally {
    sum: f64,
    issues: usize,
    samples: usize,
    values: Vec<f64>,
    parts: HashMap<Key, (f64, usize)>,
}

impl Tally {
    fn add(&mut self, v: Option<f64>, duration: bool) {
        self.issues += 1;
        if let Some(v) = v {
            self.samples += 1;
            self.sum += v;
            if duration {
                self.values.push(v);
            }
        }
    }
    fn value(&mut self, duration: bool) -> Option<f64> {
        if duration {
            median(&mut self.values)
        } else {
            Some(self.sum)
        }
    }
}

/// Fixed order of the dimensions that have one; `None`: order by size.
fn natural(dim: Dimension, key: Key, l: &Lookup) -> Option<(i64, i64)> {
    match (dim, key) {
        (Dimension::Status, Key::Num(k)) => Some((0, k)),
        // Urgent, high, medium, low, no priority.
        (Dimension::Priority, Key::Num(p)) => Some((0, if p == 0 { 5 } else { p })),
        (Dimension::Cycle, Key::Id(u)) => {
            let c = l.cycles.iter().find(|c| c.id == u);
            Some((0, c.map_or(i64::MAX, |c| c.starts)))
        }
        (_, Key::Unset) => Some((1, 0)),
        _ => None,
    }
}

/// Sort `items` (key, size) the way values of `dim` are listed.
fn order(items: &mut [(Key, f64)], dim: Dimension, l: &Lookup) {
    let mut names: HashMap<Key, String> = HashMap::new();
    for (k, _) in items.iter() {
        names.insert(*k, k.label(dim, l).to_lowercase());
    }
    items.sort_by(|a, b| {
        let (na, nb) = (natural(dim, a.0, l), natural(dim, b.0, l));
        // Values without a natural place sit before "unset", ordered among themselves by size.
        let rank = |n: Option<(i64, i64)>| n.unwrap_or((0, 0));
        rank(na)
            .cmp(&rank(nb))
            .then_with(|| b.1.total_cmp(&a.1))
            .then_with(|| names[&a.0].cmp(&names[&b.0]))
            .then_with(|| a.0.cmp(&b.0))
    });
}

/// Break `facts` down as `cfg` asks.
pub fn aggregate(facts: &[Fact], cfg: &Config, l: &Lookup) -> Report {
    let duration = cfg.measure.is_duration();
    let segment = cfg.effective_segment();
    let mut tallies: HashMap<Key, Tally> = HashMap::new();
    let mut seg_totals: HashMap<Key, f64> = HashMap::new();
    let mut total = Tally::default();
    let (mut slice_keys, mut seg_keys) = (vec![], vec![]);
    for f in facts {
        let v = sample(f, cfg.measure);
        total.add(v, duration);
        if let Some(s) = segment {
            keys(f, s, &mut seg_keys);
            for k in &seg_keys {
                *seg_totals.entry(*k).or_default() += v.unwrap_or(0.);
            }
        }
        keys(f, cfg.slice, &mut slice_keys);
        for k in &slice_keys {
            let t = tallies.entry(*k).or_default();
            t.add(v, duration);
            if segment.is_some() {
                for sk in &seg_keys {
                    let p = t.parts.entry(*sk).or_default();
                    p.0 += v.unwrap_or(0.);
                    p.1 += 1;
                }
            }
        }
    }
    let segments: Vec<Key> = match segment {
        Some(s) => {
            let mut v: Vec<(Key, f64)> = seg_totals.into_iter().collect();
            order(&mut v, s, l);
            v.into_iter().map(|(k, _)| k).collect()
        }
        None => vec![],
    };
    let mut ranked: Vec<(Key, f64)> = tallies
        .iter_mut()
        .map(|(k, t)| (*k, t.value(duration).unwrap_or(-1.)))
        .collect();
    order(&mut ranked, cfg.slice, l);
    let buckets = ranked
        .into_iter()
        .filter_map(|(key, _)| tallies.remove(&key).map(|t| (key, t)))
        .map(|(key, mut t)| Bucket {
            key,
            value: t.value(duration),
            issues: t.issues,
            samples: t.samples,
            parts: segments
                .iter()
                .filter_map(|s| {
                    t.parts.get(s).map(|(value, issues)| Part {
                        key: *s,
                        value: *value,
                        issues: *issues,
                    })
                })
                .collect(),
        })
        .collect();
    Report {
        buckets,
        total: total.value(duration),
        issues: total.issues,
        samples: total.samples,
        segments,
    }
}
