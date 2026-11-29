//! Fractional indexing wrapper. Keys are strings that sort lexicographically.
use fractional_index::FractionalIndex;

/// A key strictly between `a` and `b` (either may be open).
pub fn between(a: Option<&str>, b: Option<&str>) -> String {
    let a = a.and_then(|s| FractionalIndex::from_string(s).ok());
    let b = b.and_then(|s| FractionalIndex::from_string(s).ok());
    match (a, b) {
        (Some(a), Some(b)) => inside(&a, &b),
        (a, b) => FractionalIndex::new(a.as_ref(), b.as_ref()),
    }
    .map(|k| k.to_string())
    .unwrap_or_else(|| FractionalIndex::default().to_string())
}

/// A key between two, `None` unless `a` sorts before `b`.
///
/// The library takes one from each byte of `b` as it walks past what the two share, which
/// overflows on a zero byte (many keys filed first make those). It only needs to see where they
/// differ, so the shared start is set aside and put back.
fn inside(a: &FractionalIndex, b: &FractionalIndex) -> Option<FractionalIndex> {
    let (low, high) = (a.as_bytes(), b.as_bytes());
    if low >= high {
        return None;
    }
    // The last byte of each ends it, and stays.
    let shorter = low.len().min(high.len()) - 1;
    let shared = (0..shorter).take_while(|&i| low[i] == high[i]).count();
    let rest = |key: &[u8]| FractionalIndex::from_bytes(key[shared..].to_vec()).ok();
    let middle = FractionalIndex::new_between(&rest(low)?, &rest(high)?)?;
    let mut bytes = low[..shared].to_vec();
    bytes.extend_from_slice(middle.as_bytes());
    FractionalIndex::from_bytes(bytes).ok()
}
pub fn first() -> String {
    FractionalIndex::default().to_string()
}
/// Needs a rebalance when keys grow beyond this many characters.
pub const REBALANCE_LEN: usize = 48;
/// `n` ascending keys with O(log n) length (balanced bisection). Used for seeding and by the
/// server rebalancer; sequential `between(prev, None)` would grow keys linearly.
pub fn spread(n: usize) -> Vec<String> {
    fn go(lo: Option<&str>, hi: Option<&str>, n: usize, out: &mut Vec<String>) {
        if n == 0 {
            return;
        }
        let mid = n / 2;
        go(lo, hi, 0, out);
        let key = between(lo, hi);
        let mut left = Vec::with_capacity(mid);
        go_collect(lo, Some(&key), mid, &mut left);
        let mut right = Vec::with_capacity(n - mid - 1);
        go_collect(Some(&key), hi, n - mid - 1, &mut right);
        out.extend(left);
        out.push(key);
        out.extend(right);
    }
    fn go_collect(lo: Option<&str>, hi: Option<&str>, n: usize, out: &mut Vec<String>) {
        go(lo, hi, n, out)
    }
    let mut out = Vec::with_capacity(n);
    go(None, None, n, &mut out);
    out
}
/// Alias kept for the rebalancer's intent.
pub fn rebalance(n: usize) -> Vec<String> {
    spread(n)
}

/// New keys for `n` items inserted at `index` of a column whose keys (ascending, without those
/// items) are `keys`: `(inserted keys, replacement keys)`. Replacements are `(index, key)` for the
/// following items that tie with the key before the gap and so have to move up.
pub fn for_insert(keys: &[String], index: usize, n: usize) -> (Vec<String>, Vec<(usize, String)>) {
    let index = index.min(keys.len());
    let mut low = index.checked_sub(1).map(|i| keys[i].clone());
    // Items after the gap that do not sort after the one before it get fresh keys too.
    let mut end = index;
    while end < keys.len() && low.as_ref().is_some_and(|l| keys[end] <= *l) {
        end += 1;
    }
    let high = keys.get(end).map(String::as_str);
    let mut fresh = Vec::with_capacity(n + end - index);
    for _ in 0..n + (end - index) {
        let k = between(low.as_deref(), high);
        fresh.push(k.clone());
        low = Some(k);
    }
    let rest = fresh.split_off(n);
    (fresh, (index..end).zip(rest).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted_with(keys: &[String], at: usize, n: usize) -> Vec<String> {
        let (fresh, shifted) = for_insert(keys, at, n);
        let mut all = keys.to_vec();
        for (i, k) in shifted {
            all[i] = k;
        }
        let at = at.min(all.len());
        all.splice(at..at, fresh);
        all
    }

    fn ascending(v: &[String]) -> bool {
        v.windows(2).all(|w| w[0] < w[1])
    }

    #[test]
    fn keys_fit_the_gap_at_either_end_and_between() {
        let keys = spread(4);
        for at in 0..=4 {
            let out = sorted_with(&keys, at, 1);
            assert!(ascending(&out), "at {at}: {out:?}");
            assert!(for_insert(&keys, at, 1).1.is_empty());
        }
        assert!(ascending(&sorted_with(&keys, 2, 3)));
        assert!(ascending(&sorted_with(&[], 0, 2)));
    }

    #[test]
    fn tied_neighbours_are_pushed_up_so_the_position_holds() {
        let k = spread(2);
        let keys = vec![k[0].clone(), k[0].clone(), k[0].clone(), k[1].clone()];
        let (_, shifted) = for_insert(&keys, 1, 1);
        assert_eq!(shifted.iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 2]);
        assert!(ascending(&sorted_with(&keys, 1, 1)));
    }
}
