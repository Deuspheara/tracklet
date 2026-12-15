//! When each issue last changed and how long it has had its status, from the server's
//! `IssueActivity` rows, plus the time an issue spent in each status, from its history.
//! Owns: `Activity`, `Times`, `time_in_statuses`, `duration_text`. Entry points:
//! `Lookup::build` (all rows), `Tracklet::on_data` (changes), ordering, filters and rows (reads).
//! Not allowed: rendering or mutation.
use crate::i18n;
use model::*;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use sync_client::Pool;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Times {
    pub updated_at: i64,
    pub state_since: i64,
}

/// A shared index by issue id, kept current change by change so that sorting and filtering ten
/// thousand rows does not rebuild the lookup tables on every edit.
#[derive(Clone, Debug, Default)]
pub struct Activity(Arc<RwLock<HashMap<Uuid, Times>>>);

fn times(row: &Row) -> Times {
    Times {
        updated_at: row.int("updated_at"),
        state_since: row.int("state_since"),
    }
}

impl Activity {
    pub fn from_pool(pool: &Pool) -> Activity {
        let map = pool
            .all(ModelKind::IssueActivity)
            .map(|r| (issue_activity_id(r.id), times(r)))
            .collect();
        Activity(Arc::new(RwLock::new(map)))
    }

    /// The times of `issue`. Until the server has said otherwise (a new issue not yet sent, a
    /// server from before activity rows) both are its creation.
    pub fn of(&self, issue: &Row) -> Times {
        let created = issue.int("created_at");
        self.0
            .read()
            .ok()
            .and_then(|m| m.get(&issue.id).copied())
            .unwrap_or(Times {
                updated_at: created,
                state_since: created,
            })
    }

    /// Take in the new state of activity row `id`; returns the issue it is about.
    pub fn apply(&self, pool: &Pool, id: Uuid) -> Uuid {
        let issue = issue_activity_id(id);
        if let Ok(mut map) = self.0.write() {
            match pool.get(ModelKind::IssueActivity, id) {
                Some(r) => map.insert(issue, times(r)),
                None => map.remove(&issue),
            };
        }
        issue
    }
}

/// How long `issue` has had each status it has been in, in milliseconds, in the order it first
/// entered them; the current status counts up to `now`. `history` is the issue's history rows
/// (any order). A status no longer in the history's reach counts from the issue's creation.
pub fn time_in_statuses<'a>(
    issue: &Row,
    history: impl IntoIterator<Item = &'a Row>,
    now: i64,
) -> Vec<(Uuid, i64)> {
    let status = |r: &Row, key: &str| Uuid::parse_str(r.str(key)).ok();
    let mut moves: Vec<&Row> = history
        .into_iter()
        .filter(|h| h.str("field") == "state_id")
        .collect();
    moves.sort_by_key(|h| (h.int("created_at"), h.id));
    let first = moves
        .first()
        .and_then(|h| status(h, "from_value"))
        .or_else(|| issue.id_field("state_id"));
    let mut spent: Vec<(Uuid, i64)> = vec![];
    let mut add = |state: Option<Uuid>, ms: i64| {
        let Some(state) = state else { return };
        match spent.iter_mut().find(|(s, _)| *s == state) {
            Some((_, total)) => *total += ms.max(0),
            None => spent.push((state, ms.max(0))),
        }
    };
    let (mut state, mut since) = (first, issue.int("created_at"));
    for m in moves {
        let at = m.int("created_at");
        add(state, at - since);
        (state, since) = (status(m, "to_value"), at.max(since));
    }
    add(state, now - since);
    spent
}

/// A length of time as one rounded-down unit: `5m`, `3h`, `12d`; under a minute is `<1m`.
pub fn duration_text(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    match s {
        0..=59 => "<1m".into(),
        60..=3599 => i18n::fill(i18n::t(i18n::MAC_DATA_MINUTES), "n", s / 60),
        3600..=86_399 => i18n::fill(i18n::t(i18n::MAC_DATA_HOURS), "n", s / 3600),
        _ => i18n::fill(i18n::t(i18n::MAC_DATA_DAYS), "n", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;

    fn issue(state: Uuid) -> Row {
        let mut f = Fields::new();
        f.insert("state_id".into(), Value::Id(state));
        f.insert("created_at".into(), Value::Int(HOUR));
        Row::new(ModelKind::Issue, Uuid::from_u128(1), f)
    }

    fn moved(n: u128, from: Uuid, to: Uuid, at: i64) -> Row {
        let mut f = Fields::new();
        f.insert("field".into(), Value::Str("state_id".into()));
        f.insert("from_value".into(), Value::Str(from.to_string()));
        f.insert("to_value".into(), Value::Str(to.to_string()));
        f.insert("created_at".into(), Value::Int(at));
        Row::new(ModelKind::IssueHistory, Uuid::from_u128(n), f)
    }

    #[test]
    fn repeated_stays_add_up_and_the_current_status_counts_until_now() {
        let (todo, doing) = (Uuid::from_u128(10), Uuid::from_u128(11));
        let history = [
            moved(3, doing, todo, 6 * HOUR),
            moved(2, todo, doing, 3 * HOUR),
            moved(4, todo, doing, 7 * HOUR),
        ];
        let spent = time_in_statuses(&issue(doing), &history, 12 * HOUR);
        assert_eq!(spent, [(todo, 3 * HOUR), (doing, 8 * HOUR)]);
    }

    #[test]
    fn an_issue_that_never_moved_has_been_in_its_status_since_creation() {
        let todo = Uuid::from_u128(10);
        let spent = time_in_statuses(&issue(todo), [], 3 * HOUR);
        assert_eq!(spent, [(todo, 2 * HOUR)]);
    }

    #[test]
    fn durations_read_in_one_unit() {
        let cases = [0, 90_000, 5 * HOUR, 49 * HOUR].map(duration_text);
        assert_eq!(cases, ["<1m", "1m", "5h", "2d"]);
    }

    #[test]
    fn an_issue_without_a_row_counts_from_its_creation() {
        let mut pool = Pool::new();
        let a = issue(Uuid::from_u128(10));
        let index = Activity::from_pool(&pool);
        assert_eq!(index.of(&a).updated_at, HOUR);
        let id = issue_activity_id(a.id);
        let mut f = Fields::new();
        f.insert("updated_at".into(), Value::Int(9 * HOUR));
        f.insert("state_since".into(), Value::Int(5 * HOUR));
        pool.set(Row::new(ModelKind::IssueActivity, id, f));
        assert_eq!(index.apply(&pool, id), a.id);
        assert_eq!(
            index.of(&a),
            Times {
                updated_at: 9 * HOUR,
                state_since: 5 * HOUR
            }
        );
        pool.remove(ModelKind::IssueActivity, id);
        index.apply(&pool, id);
        assert_eq!(index.of(&a).state_since, HOUR);
    }
}
