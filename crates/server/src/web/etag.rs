//! "Not modified" for reads of a workspace.
//!
//! An answer is made of who asked, what was asked, the rows the read looked at and, for some,
//! the time. Its `ETag` says which kinds of rows were looked at and whether the time mattered,
//! and holds a digest of all that. When a client sends the tag back, the digest is made again
//! from the rows as they are now: if it is the same the answer would be too, and it is not made.
//! Nothing lists what each route reads: the workspace notes it as the route reads (`Trace`), and
//! a read that also looks anywhere else gets no tag.
//!
//! Browsers are told to keep nothing (`never_stored`), so only a client that keeps its own copy
//! sends a tag back.
//! Owns: `Trace`, `Question`.
use super::cache::Snapshot;
use model::ModelKind;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// How finely time counts for an answer that depends on it (a snooze ends, a day passes).
const CLOCK_MS: i64 = 60_000;

const _: () = assert!(ModelKind::ALL.len() <= u64::BITS as usize);

/// What one request has looked at.
#[derive(Default)]
pub struct Trace {
    kinds: AtomicU64,
    clock: AtomicBool,
    elsewhere: AtomicBool,
}

impl Trace {
    pub fn rows(&self, model: ModelKind) {
        self.kinds.fetch_or(1 << model as u32, Ordering::Relaxed);
    }

    pub fn clock(&self) {
        self.clock.store(true, Ordering::Relaxed);
    }

    /// Something other than the rows and the time: nothing says when it changes.
    pub fn elsewhere(&self) {
        self.elsewhere.store(true, Ordering::Relaxed);
    }
}

/// One read as asked, against the rows held for it.
pub struct Question {
    /// A digest of who asks and what.
    asked: u64,
    snapshot: Arc<Snapshot>,
    now_ms: i64,
}

impl Question {
    pub fn new(asked: impl Hash, snapshot: Arc<Snapshot>, now_ms: i64) -> Question {
        let mut digest = DefaultHasher::new();
        asked.hash(&mut digest);
        Question {
            asked: digest.finish(),
            snapshot,
            now_ms,
        }
    }

    /// The tag of an answer made having looked at what `trace` says, if it can have one.
    pub fn tag(&self, trace: &Trace) -> Option<String> {
        let kinds = trace.kinds.load(Ordering::Relaxed);
        let clock = trace.clock.load(Ordering::Relaxed);
        (!trace.elsewhere.load(Ordering::Relaxed)).then(|| self.written(kinds, clock))
    }

    /// The tag among those `offered` (an `If-None-Match` header) that still stands.
    pub fn standing(&self, offered: &str) -> Option<String> {
        offered.split(',').map(str::trim).find_map(|tag| {
            let said = tag.strip_prefix("W/\"")?.strip_suffix('"')?;
            let mut parts = said.split('.');
            let kinds = u64::from_str_radix(parts.next()?, 16).ok()?;
            let clock = parts.next()? == "1";
            (self.written(kinds, clock) == tag).then(|| tag.to_string())
        })
    }

    fn written(&self, kinds: u64, clock: bool) -> String {
        let mut digest = DefaultHasher::new();
        self.asked.hash(&mut digest);
        self.snapshot.lineage().hash(&mut digest);
        for model in ModelKind::ALL {
            if kinds & (1 << *model as u32) != 0 {
                self.snapshot.version(*model).hash(&mut digest);
            }
        }
        if clock {
            self.now_ms.div_euclid(CLOCK_MS).hash(&mut digest);
        }
        let (clock, digest) = (u8::from(clock), digest.finish());
        format!("W/\"{kinds:x}.{clock}.{digest:016x}\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(snapshot: &Arc<Snapshot>, now_ms: i64) -> Question {
        Question::new("ada asks for her issues", snapshot.clone(), now_ms)
    }

    #[test]
    fn a_tag_stands_until_what_was_read_changes() {
        let snapshot = Arc::new(Snapshot::from_rows(1, vec![]));
        let trace = Trace::default();
        trace.rows(ModelKind::Issue);
        let tag = question(&snapshot, 0).tag(&trace).unwrap();
        let offered = format!("W/\"junk\", {tag}");
        assert_eq!(
            question(&snapshot, CLOCK_MS * 9).standing(&offered),
            Some(tag.clone())
        );
        // Someone else, another question or rows loaded afresh.
        let other = Question::new("alan asks", snapshot.clone(), 0);
        assert_eq!(other.standing(&tag), None);
        let reloaded = Arc::new(Snapshot::from_rows(1, vec![]));
        assert_eq!(question(&reloaded, 0).standing(&tag), None);
        for nonsense in ["", "*", "W/\"1\"", "W/\"zz.0.0\""] {
            assert_eq!(question(&snapshot, 0).standing(nonsense), None);
        }
    }

    #[test]
    fn an_answer_that_read_the_clock_stands_for_the_minute() {
        let snapshot = Arc::new(Snapshot::from_rows(1, vec![]));
        let trace = Trace::default();
        trace.clock();
        let tag = question(&snapshot, CLOCK_MS).tag(&trace).unwrap();
        let within = question(&snapshot, 2 * CLOCK_MS - 1);
        assert!(within.standing(&tag).is_some());
        assert!(question(&snapshot, 2 * CLOCK_MS).standing(&tag).is_none());
        trace.elsewhere();
        assert!(within.tag(&trace).is_none());
    }
}
