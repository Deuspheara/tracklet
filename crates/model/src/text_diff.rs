//! What changed between two texts, line by line: for the history of issue descriptions
//! (TRK-209). The server sends it to the browser and phone apps; the desktop calls it itself, so
//! every app shows the same change.
//!
//! Owns: `line_diff`, `hunks`, `unified`, `Change`, `Line`, `Hunk`. Pure, no dependency.
use serde::Serialize;

/// Above this many line pairs to compare, the changed middle is shown as removed then added
/// rather than matched line by line.
const MAX_CELLS: usize = 4_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Kept,
    Added,
    Removed,
}

/// One line of the result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub change: Change,
    pub text: String,
}

/// Changed lines with up to `context` kept lines around them, numbered from 1 as in a unified
/// diff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hunk {
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
    pub lines: Vec<Line>,
}

fn lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        vec![]
    } else {
        text.lines().collect()
    }
}

/// Every line of `old` and `new`, each kept, removed or added; removed before added where a
/// stretch changed.
pub fn line_diff(old: &str, new: &str) -> Vec<Line> {
    let (a, b) = (lines(old), lines(new));
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..]
        .iter()
        .rev()
        .zip(b[start..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (mid_a, mid_b) = (&a[start..a.len() - end], &b[start..b.len() - end]);
    let line = |change, text: &str| Line {
        change,
        text: text.to_string(),
    };
    let mut out: Vec<Line> = a[..start].iter().map(|t| line(Change::Kept, t)).collect();
    if mid_a.len().saturating_mul(mid_b.len()) > MAX_CELLS {
        out.extend(mid_a.iter().map(|t| line(Change::Removed, t)));
        out.extend(mid_b.iter().map(|t| line(Change::Added, t)));
    } else {
        out.extend(matched(mid_a, mid_b, &line));
    }
    out.extend(a[a.len() - end..].iter().map(|t| line(Change::Kept, t)));
    out
}

/// The longest common subsequence of `a` and `b`, walked into kept, removed and added lines.
fn matched(a: &[&str], b: &[&str], line: &dyn Fn(Change, &str) -> Line) -> Vec<Line> {
    let (n, m) = (a.len(), b.len());
    // `common[i][j]`: the longest common run of `a[i..]` and `b[j..]`.
    let mut common = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            common[i][j] = if a[i] == b[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = vec![];
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            out.push(line(Change::Kept, a[i]));
            i += 1;
            j += 1;
        } else if i < n && (j == m || common[i + 1][j] >= common[i][j + 1]) {
            out.push(line(Change::Removed, a[i]));
            i += 1;
        } else {
            out.push(line(Change::Added, b[j]));
            j += 1;
        }
    }
    out
}

/// How many lines were added and removed.
pub fn counts(diff: &[Line]) -> (usize, usize) {
    let of = |c| diff.iter().filter(|l| l.change == c).count();
    (of(Change::Added), of(Change::Removed))
}

/// The changes of `old` to `new` in hunks with `context` kept lines around each.
pub fn hunks(old: &str, new: &str, context: usize) -> Vec<Hunk> {
    let diff = line_diff(old, new);
    // Old and new line number (from 0) before each line of `diff`.
    let mut at = Vec::with_capacity(diff.len());
    let (mut o, mut n) = (0, 0);
    for l in &diff {
        at.push((o, n));
        match l.change {
            Change::Kept => {
                o += 1;
                n += 1;
            }
            Change::Removed => o += 1,
            Change::Added => n += 1,
        }
    }
    let changed: Vec<usize> = (0..diff.len())
        .filter(|&i| diff[i].change != Change::Kept)
        .collect();
    let mut out: Vec<Hunk> = vec![];
    let mut k = 0;
    while k < changed.len() {
        let from = changed[k].saturating_sub(context);
        let mut to = (changed[k] + context + 1).min(diff.len());
        k += 1;
        // Changes whose context touches join one hunk.
        while k < changed.len() && changed[k] <= to + context {
            to = (changed[k] + context + 1).min(diff.len());
            k += 1;
        }
        let part = &diff[from..to];
        let old_lines = part.iter().filter(|l| l.change != Change::Added).count();
        let new_lines = part.iter().filter(|l| l.change != Change::Removed).count();
        let (o, n) = at[from];
        out.push(Hunk {
            // An empty side starts at the line before it, as `diff -u` writes it.
            old_start: if old_lines == 0 { o } else { o + 1 },
            old_lines,
            new_start: if new_lines == 0 { n } else { n + 1 },
            new_lines,
            lines: part.to_vec(),
        });
    }
    out
}

/// The changes of `old` to `new` as a unified diff without file headers, 3 lines of context.
pub fn unified(old: &str, new: &str) -> String {
    let mut out = String::new();
    for h in hunks(old, new, 3) {
        out.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            h.old_start, h.old_lines, h.new_start, h.new_lines
        ));
        for l in h.lines {
            let mark = match l.change {
                Change::Kept => ' ',
                Change::Added => '+',
                Change::Removed => '-',
            };
            out.push(mark);
            out.push_str(&l.text);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(old: &str, new: &str) -> String {
        line_diff(old, new)
            .iter()
            .map(|l| match l.change {
                Change::Kept => format!(" {}", l.text),
                Change::Added => format!("+{}", l.text),
                Change::Removed => format!("-{}", l.text),
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn empty_and_equal_texts() {
        assert!(line_diff("", "").is_empty());
        assert_eq!(marks("", "a\nb"), "+a|+b");
        assert_eq!(marks("a\nb", ""), "-a|-b");
        assert_eq!(marks("a\nb", "a\nb"), " a| b");
        assert!(hunks("same", "same", 3).is_empty());
        assert_eq!(unified("same", "same"), "");
    }

    #[test]
    fn a_change_in_the_middle_keeps_the_rest() {
        assert_eq!(marks("a\nb\nc", "a\nx\nc"), " a|-b|+x| c");
        assert_eq!(marks("a\nc", "a\nb\nc"), " a|+b| c");
        assert_eq!(marks("a\nb\nc\nd", "b\nd\ne"), "-a| b|-c| d|+e");
        assert_eq!(counts(&line_diff("a\nb\nc\nd", "b\nd\ne")), (1, 2));
    }

    #[test]
    fn hunks_carry_context_and_line_numbers() {
        let old = (1..=20)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let new = old.replace("\n5\n", "\nfive\n").replace("\n18\n", "\n");
        let h = hunks(&old, &new, 2);
        assert_eq!(h.len(), 2, "{h:?}");
        assert_eq!(
            (
                h[0].old_start,
                h[0].old_lines,
                h[0].new_start,
                h[0].new_lines
            ),
            (3, 5, 3, 5)
        );
        assert_eq!(
            (
                h[1].old_start,
                h[1].old_lines,
                h[1].new_start,
                h[1].new_lines
            ),
            (16, 5, 16, 4)
        );
        // Close changes share a hunk.
        let near = old
            .replace("\n5\n", "\nfive\n")
            .replace("\n8\n", "\neight\n");
        assert_eq!(hunks(&old, &near, 2).len(), 1);
        assert_eq!(
            unified("a\nb\nc", "a\nB\nc"),
            "@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n"
        );
        assert_eq!(unified("", "new"), "@@ -0,0 +1,1 @@\n+new\n");
    }

    #[test]
    fn very_long_texts_are_not_matched_line_by_line() {
        let old: String = (0..2_500).map(|n| format!("old {n}\n")).collect();
        let new: String = (0..2_500).map(|n| format!("new {n}\n")).collect();
        let diff = line_diff(&old, &new);
        assert_eq!(counts(&diff), (2_500, 2_500));
        assert_eq!(diff[0].change, Change::Removed);
        assert_eq!(diff[2_500].change, Change::Added);
    }
}
