//! Three-way merge of a plain-text edit: what the user changed in an editor, replayed on top of
//! whatever the value became meanwhile, without dropping either side's insertions.
//! Owns: `merge_text`, `splice_between`. Pure functions, no gpui.

/// Above this many token pairs the alignment falls back to "common prefix and suffix".
const MAX_CELLS: usize = 4_000_000;

/// Words, and every other character on its own.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut word = None;
    for (i, c) in s.char_indices() {
        if c.is_alphanumeric() {
            word.get_or_insert(i);
        } else {
            if let Some(w) = word.take() {
                out.push(&s[w..i]);
            }
            out.push(&s[i..i + c.len_utf8()]);
        }
    }
    if let Some(w) = word {
        out.push(&s[w..]);
    }
    out
}

/// One side of the merge, relative to the base tokens.
struct Side<'a> {
    kept: Vec<bool>,
    /// `inserted[g]`: tokens added before base token `g` (`g == base.len()`: at the end).
    inserted: Vec<Vec<&'a str>>,
}

/// Align `other` with `base` on their longest common subsequence of tokens.
fn align<'a>(base: &[&str], other: &[&'a str]) -> Side<'a> {
    let (n, m) = (base.len(), other.len());
    let pre = base.iter().zip(other).take_while(|(a, b)| a == b).count();
    let suf = base[pre..]
        .iter()
        .rev()
        .zip(other[pre..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let mut side = Side {
        kept: vec![false; n],
        inserted: vec![vec![]; n + 1],
    };
    side.kept[..pre].fill(true);
    side.kept[n - suf..].fill(true);
    let (b, o) = (&base[pre..n - suf], &other[pre..m - suf]);
    let (h, w) = (b.len(), o.len());
    if h * w > MAX_CELLS {
        side.inserted[pre].extend_from_slice(o);
        return side;
    }
    // len[i][j] = longest common subsequence of b[i..] and o[j..].
    let mut len = vec![0u32; (h + 1) * (w + 1)];
    let at = |i: usize, j: usize| i * (w + 1) + j;
    for i in (0..h).rev() {
        for j in (0..w).rev() {
            len[at(i, j)] = if b[i] == o[j] {
                len[at(i + 1, j + 1)] + 1
            } else {
                len[at(i + 1, j)].max(len[at(i, j + 1)])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < h || j < w {
        if i < h && j < w && b[i] == o[j] {
            side.kept[pre + i] = true;
            i += 1;
            j += 1;
        } else if j == w || (i < h && len[at(i + 1, j)] >= len[at(i, j + 1)]) {
            // Deletions first, so a replacement lands after the token it replaces.
            i += 1;
        } else {
            side.inserted[pre + i].push(o[j]);
            j += 1;
        }
    }
    side
}

/// `mine` (edited from `base`) merged with `theirs` (also edited from `base`): a token survives
/// only if both kept it, and both sides' insertions are present (theirs first at the same place).
pub fn merge_text(base: &str, mine: &str, theirs: &str) -> String {
    if theirs == base || theirs == mine {
        return mine.to_string();
    }
    if mine == base {
        return theirs.to_string();
    }
    let b = tokens(base);
    let m = align(&b, &tokens(mine));
    let t = align(&b, &tokens(theirs));
    let mut out = String::new();
    for g in 0..=b.len() {
        out.extend(t.inserted[g].iter().copied());
        if m.inserted[g] != t.inserted[g] {
            out.extend(m.inserted[g].iter().copied());
        }
        if g < b.len() && m.kept[g] && t.kept[g] {
            out.push_str(b[g]);
        }
    }
    out
}

/// The single splice turning `from` into `to`: `(char position, chars removed, inserted text)`.
/// `None` when they are equal.
pub fn splice_between(from: &str, to: &str) -> Option<(usize, usize, String)> {
    if from == to {
        return None;
    }
    let a: Vec<char> = from.chars().collect();
    let b: Vec<char> = to.chars().collect();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    Some((
        pre,
        a.len() - pre - suf,
        b[pre..b.len() - suf].iter().collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_text_without_a_remote_change_is_my_text() {
        assert_eq!(merge_text("a b c", "a B c", "a b c"), "a B c");
        assert_eq!(merge_text("a b c", "a b c", "a b c d"), "a b c d");
    }

    #[test]
    fn merge_text_keeps_disjoint_edits_from_both_sides() {
        assert_eq!(
            merge_text(
                "Ship the fix on Friday.",
                "Ship the patch on Friday.",
                "Ship the fix on Monday."
            ),
            "Ship the patch on Monday."
        );
    }

    #[test]
    fn merge_text_never_drops_remote_insertions() {
        let m = merge_text("alpha beta", "gamma", "alpha beta (reviewed)");
        assert!(m.contains("gamma") && m.contains("(reviewed)"), "{m}");
        let m = merge_text("one two", "one 2", "one deux");
        assert!(m.contains('2') && m.contains("deux"), "{m}");
    }

    #[test]
    fn splice_between_counts_chars_not_bytes() {
        assert_eq!(splice_between("é a", "é b"), Some((2, 1, "b".into())));
        assert_eq!(splice_between("ab", "ab"), None);
        assert_eq!(splice_between("aaa", "aa"), Some((2, 1, String::new())));
    }
}
