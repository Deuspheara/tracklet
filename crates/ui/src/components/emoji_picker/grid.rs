//! Cursor movement over the picker's grid: sections of rows of up to `COLUMNS` cells.
//! Owns: `Move`, `step` (pure, unit-tested). Not allowed: drawing, gpui.

/// Cells per row.
pub(super) const COLUMNS: usize = 8;

/// A cursor key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Move {
    Left,
    Right,
    Up,
    Down,
    First,
    Last,
}

/// Where the cursor goes from cell `at` in a grid whose rows hold `rows[i]` cells (flat indices
/// run row by row). Left / Right wrap through the whole grid; Up / Down keep the column (clamped
/// to shorter rows) and wrap from the first row to the last.
pub(super) fn step(rows: &[usize], at: usize, m: Move) -> usize {
    let total: usize = rows.iter().sum();
    if total == 0 {
        return 0;
    }
    let at = at.min(total - 1);
    match m {
        Move::Left => (at + total - 1) % total,
        Move::Right => (at + 1) % total,
        Move::First => 0,
        Move::Last => total - 1,
        Move::Up | Move::Down => {
            let (mut row, mut start) = (0, 0);
            while at >= start + rows[row] {
                start += rows[row];
                row += 1;
            }
            let col = at - start;
            let n = rows.len();
            let to = if m == Move::Up {
                (row + n - 1) % n
            } else {
                (row + 1) % n
            };
            let to_start: usize = rows[..to].iter().sum();
            to_start + col.min(rows[to].saturating_sub(1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_wrap_and_keep_the_column() {
        let rows = [8, 3, 8];
        assert_eq!(step(&rows, 0, Move::Left), 18);
        assert_eq!(step(&rows, 18, Move::Right), 0);
        assert_eq!(step(&rows, 5, Move::Down), 10, "clamped to the short row");
        assert_eq!(step(&rows, 10, Move::Down), 13, "from column 2");
        assert_eq!(step(&rows, 9, Move::Up), 1);
        assert_eq!(step(&rows, 2, Move::Up), 13, "wraps to the last row");
        assert_eq!(step(&rows, 13, Move::Down), 2, "wraps to the first row");
        assert_eq!(step(&rows, 4, Move::Last), 18);
        assert_eq!(step(&rows, 4, Move::First), 0);
        assert_eq!(step(&[], 4, Move::Down), 0);
    }
}
