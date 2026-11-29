//! A snapshot's versions stay what they were, and what it looks up is what reading every row
//! would find.
use super::*;
use model::Fields;

fn row(model: ModelKind, id: Uuid, title: &str) -> Row {
    let mut f = Fields::new();
    f.insert("title".into(), Value::Str(title.into()));
    Row::new(model, id, f)
}

#[test]
fn a_changed_table_leaves_the_older_version_as_it_was() {
    let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let old = Snapshot::from_rows(1, vec![row(ModelKind::Issue, a, "first")]);
    let mut new = old.clone();
    new.set(
        ModelKind::Issue,
        a,
        Some(row(ModelKind::Issue, a, "second")),
    );
    new.set(ModelKind::Issue, b, Some(row(ModelKind::Issue, b, "other")));
    assert_eq!(old.entries(ModelKind::Issue).count(), 1);
    assert_eq!(
        old.entry(ModelKind::Issue, a).unwrap().row.str("title"),
        "first"
    );
    assert_eq!(
        new.entry(ModelKind::Issue, a).unwrap().row.str("title"),
        "second"
    );
    // Only the changed kind has another version.
    assert_eq!(new.lineage(), old.lineage());
    assert_ne!(new.version(ModelKind::Issue), old.version(ModelKind::Issue));
    assert_eq!(new.version(ModelKind::Team), old.version(ModelKind::Team));
    new.set(ModelKind::Issue, a, None);
    assert!(new.entry(ModelKind::Issue, a).is_none());
    assert_eq!(new.entries(ModelKind::Issue).count(), 1);
}

/// A fixed course of numbers, the same on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    /// One of a few ids, so that rows often share one; sometimes none.
    fn pointer(&mut self) -> Value {
        match self.below(5) {
            0 => Value::Null,
            n => Value::Id(Uuid::from_u128(1000 + u128::from(n))),
        }
    }
}

const KINDS: [ModelKind; 2] = [ModelKind::Issue, ModelKind::IssueActivity];
const FIELDS: [&str; 3] = ["parent_id", "issue_id", "number"];

fn random_row(dice: &mut Dice, model: ModelKind, id: Uuid) -> Row {
    let mut f = Fields::new();
    f.insert("parent_id".into(), dice.pointer());
    f.insert("issue_id".into(), dice.pointer());
    f.insert("number".into(), Value::Int(dice.below(4) as i64));
    f.insert("updated_at".into(), Value::Int(dice.below(100) as i64));
    f.insert("state_since".into(), Value::Int(dice.below(100) as i64));
    Row::new(model, id, f)
}

/// Every value some row could be looked up by.
fn keys() -> impl Iterator<Item = Key> {
    let ids = (1..5).map(|n| Key::Id(Uuid::from_u128(1000 + n)));
    ids.chain((0..4).map(Key::Int))
}

fn looked_up(snap: &Snapshot, model: ModelKind, field: &'static str, key: Key) -> Vec<Uuid> {
    let mut ids: Vec<Uuid> = snap.matching(model, field, key).map(|e| e.row.id).collect();
    ids.sort();
    ids
}

fn searched(snap: &Snapshot, model: ModelKind, field: &str, key: Key) -> Vec<Uuid> {
    let mut ids: Vec<Uuid> = snap
        .entries(model)
        .filter(|e| Key::of(&e.row, field) == Some(key))
        .map(|e| e.row.id)
        .collect();
    ids.sort();
    ids
}

fn agrees(snap: &Snapshot, dice: &mut Dice) {
    for model in KINDS {
        for field in FIELDS {
            // Not every index every time: some are made late, from a version already changed.
            if dice.below(3) == 0 {
                continue;
            }
            for key in keys() {
                assert_eq!(
                    looked_up(snap, model, field, key),
                    searched(snap, model, field, key),
                    "{model:?}.{field} = {key:?}"
                );
            }
        }
    }
    if dice.below(2) == 0 {
        let times = snap.issue_times();
        let mut read: HashMap<Uuid, Vec<(i64, i64)>> = HashMap::new();
        for e in snap.entries(ModelKind::IssueActivity) {
            if let Some(issue) = e.row.id_field("issue_id") {
                let both = (e.row.int("updated_at"), e.row.int("state_since"));
                read.entry(issue).or_default().push(both);
            }
        }
        assert_eq!(times.updated.len(), read.len());
        for (issue, held) in read {
            let both = (times.updated[&issue], times.since[&issue]);
            assert!(held.contains(&both), "{issue}: {both:?} of {held:?}");
        }
    }
}

#[test]
fn what_is_looked_up_is_what_a_search_finds_after_any_changes() {
    for seed in 1..40 {
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed));
        let mut now = Snapshot::default();
        let mut earlier: Vec<Snapshot> = vec![];
        for _ in 0..60 {
            let mut next = now.clone();
            for _ in 0..=dice.below(3) {
                let model = KINDS[dice.below(2) as usize];
                let id = Uuid::from_u128(u128::from(1 + dice.below(8)));
                let row = (dice.below(4) > 0).then(|| random_row(&mut dice, model, id));
                next.set(model, id, row);
            }
            earlier.push(std::mem::replace(&mut now, next));
            agrees(&now, &mut dice);
            // A version someone still reads is unchanged by what came after, and may only now
            // make an index.
            let old = dice.below(earlier.len() as u64) as usize;
            agrees(&earlier[old], &mut dice);
        }
    }
}
