//! Ordering and paging of issue lists. Pure: no rows, no requests.
//!
//! A page is cut by position in the order (a keyset), not by offset: the cursor holds the sort
//! key of the last item sent, so issues added or moved meanwhile do not repeat or skip rows.
//! Owns: `Rank`, `Primary`, `Place`, `SortKey`, `paginate`.
use super::display::OrderBy;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use uuid::Uuid;

/// Where a heading stands among the headings of a list. Smaller sorts first.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Rank {
    /// A coarse order, such as the workflow order of status kinds.
    pub order: i64,
    /// What orders headings within it.
    pub text: String,
    /// Tells apart headings that read the same.
    pub key: String,
}

/// The value a list is ordered by.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Primary {
    Number(i64),
    Text(String),
    Backwards(Reverse<String>),
}

/// What an issue is ordered by.
#[derive(Clone, Copy, Default)]
pub struct Values<'a> {
    pub priority: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub state_since: i64,
    pub due: Option<i64>,
    pub title: &'a str,
    /// The manual order, which also settles ties.
    pub sort_key: &'a str,
}

impl Primary {
    pub fn of(order: OrderBy, descending: bool, v: &Values) -> Primary {
        let number = match order {
            // "No priority" is 0 and belongs after "low".
            OrderBy::Priority => {
                if v.priority == 0 {
                    9
                } else {
                    v.priority
                }
            }
            OrderBy::Updated => -v.updated_at,
            OrderBy::Created => -v.created_at,
            OrderBy::Due => v.due.unwrap_or(i64::MAX),
            OrderBy::TimeInStatus => v.state_since,
            OrderBy::Manual => 0,
            OrderBy::Title => {
                let title = v.title.to_lowercase();
                return if descending {
                    Primary::Backwards(Reverse(title))
                } else {
                    Primary::Text(title)
                };
            }
        };
        Primary::Number(if descending {
            number.saturating_neg()
        } else {
            number
        })
    }
}

/// The place of one issue among those under the same headings.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Place {
    /// Finished issues listed by when they were finished come after the rest.
    pub finished: bool,
    pub primary: Primary,
    pub tie: String,
    pub id: Uuid,
}

/// The place of one issue in a list. Smaller sorts first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SortKey {
    pub group: Rank,
    pub part: Rank,
    /// The places of the parents it is listed under, topmost first, then its own: so a
    /// sub-issue follows its parent.
    pub path: Vec<Place>,
}

/// Longest cursor read back.
const CURSOR_MAX: usize = 16_384;

impl SortKey {
    /// The cursor that continues a list after this item.
    pub fn cursor(&self) -> String {
        let json = serde_json::to_vec(self).unwrap_or_default();
        json.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// `None` for a cursor this server did not make.
    pub fn from_cursor(cursor: &str) -> Option<SortKey> {
        if !cursor.is_ascii() || !cursor.len().is_multiple_of(2) || cursor.len() > CURSOR_MAX {
            return None;
        }
        let bytes = (0..cursor.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&cursor[i..i + 2], 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        serde_json::from_slice(&bytes).ok()
    }
}

/// The `limit` items that follow `after`, in order, and the cursor of the next page.
pub fn paginate<T>(
    mut items: Vec<(SortKey, T)>,
    after: Option<&SortKey>,
    limit: usize,
) -> (Vec<T>, Option<String>) {
    if let Some(after) = after {
        items.retain(|(key, _)| key > after);
    }
    let more = items.len() > limit;
    // Only the page is put in order: a list can hold tens of thousands of issues.
    if more {
        items.select_nth_unstable_by(limit, |a, b| a.0.cmp(&b.0));
        items.truncate(limit);
    }
    items.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let next = match items.last() {
        Some((key, _)) if more => Some(key.cursor()),
        _ => None,
    };
    (items.into_iter().map(|(_, item)| item).collect(), next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(order: OrderBy, descending: bool, values: Values, n: u128) -> Place {
        Place {
            finished: false,
            primary: Primary::of(order, descending, &values),
            tie: values.sort_key.to_string(),
            id: Uuid::from_u128(n),
        }
    }

    fn key(path: Vec<Place>) -> SortKey {
        SortKey {
            group: Rank::default(),
            part: Rank::default(),
            path,
        }
    }

    fn priority(priority: i64, n: u128) -> SortKey {
        let values = Values {
            priority,
            ..Values::default()
        };
        key(vec![place(OrderBy::Priority, false, values, n)])
    }

    #[test]
    fn urgent_first_and_no_priority_last_both_ways() {
        assert!(priority(1, 1) < priority(4, 2));
        assert!(priority(4, 1) < priority(0, 2));
        let down = |p| {
            let values = Values {
                priority: p,
                ..Values::default()
            };
            Primary::of(OrderBy::Priority, true, &values)
        };
        assert!(down(0) < down(1));
    }

    #[test]
    fn titles_order_either_way_ignoring_case() {
        let of = |title, descending| {
            let values = Values {
                title,
                ..Values::default()
            };
            Primary::of(OrderBy::Title, descending, &values)
        };
        assert!(of("apple", false) < of("Banana", false));
        assert!(of("Banana", true) < of("apple", true));
    }

    #[test]
    fn a_sub_issue_follows_its_parent() {
        let parent = priority(2, 1).path;
        let mut child = parent.clone();
        child.extend(priority(1, 2).path);
        assert!(key(parent.clone()) < key(child.clone()));
        assert!(key(child) < priority(3, 3));
    }

    #[test]
    fn pages_follow_one_another_without_gaps() {
        let items: Vec<(SortKey, u128)> = (1..=5).map(|n| (priority(2, n), n)).collect();
        let (first, cursor) = paginate(items.clone(), None, 2);
        let after = SortKey::from_cursor(&cursor.unwrap()).unwrap();
        let (second, _) = paginate(items.clone(), Some(&after), 2);
        assert_eq!((first, second), (vec![1, 2], vec![3, 4]));
        let (last, none) = paginate(items, Some(&priority(2, 4)), 2);
        assert_eq!((last, none), (vec![5], None));
    }

    #[test]
    fn a_made_up_cursor_is_refused() {
        for bad in ["", "z", "7b7d", "not hex"] {
            assert!(SortKey::from_cursor(bad).is_none(), "{bad}");
        }
    }
}
