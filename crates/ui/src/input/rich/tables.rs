//! Editing tables, which are lines of tab-separated cells: moving between cells, Enter and
//! Backspace, and adding or removing rows and columns.
//! Owns: `TableOp`, `TextInput::{table_next, table_previous, table_enter, table_backspace,
//! table_op, insert_table}`.
//! Not allowed: rendering.
use super::*;
use crate::i18n;

/// A change of a table's shape, at the caret.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum TableOp {
    RowBelow,
    DeleteRow,
    ColumnLeft,
    ColumnRight,
    DeleteColumn,
}

/// The byte ranges of the cells of a row that starts at `start`.
fn cells_of(row: &str, start: usize) -> Vec<Range<usize>> {
    let mut at = start;
    row.split('\t')
        .map(|c| {
            let range = at..at + c.len();
            at = range.end + 1;
            range
        })
        .collect()
}

impl TextInput {
    /// Replace `range` with `with` as one tracked edit and put the caret after it.
    pub(super) fn splice(&mut self, range: Range<usize>, with: &str, cx: &mut Context<Self>) {
        self.content =
            (self.content[..range.start].to_owned() + with + &self.content[range.end..]).into();
        let end = range.start + with.len();
        self.selected_range = end..end;
        // Blocks follow their lines until the document sends them again.
        let line = self.content[..range.start].matches('\n').count();
        let added = with.matches('\n').count();
        if added > 0 && line < self.blocks.len() {
            let kind = self.blocks[line].continued();
            let new = std::iter::repeat_n(kind, added);
            self.blocks.splice(line + 1..line + 1, new);
        }
        self.emit_change(range, with, cx);
    }

    fn cells_at(&self, off: usize) -> (Range<usize>, Vec<Range<usize>>, usize) {
        let row = self.line_bounds(off);
        let cells = cells_of(&self.content[row.clone()], row.start);
        let here = cells.iter().position(|c| off <= c.end).unwrap_or(0);
        (row, cells, here)
    }

    /// The rows of the table holding `off`, top to bottom.
    fn table_rows(&self, off: usize) -> Vec<Range<usize>> {
        let mut first = self.line_bounds(off);
        while first.start > 0 && self.block_at(first.start - 1) == Block::Table {
            first = self.line_bounds(first.start - 1);
        }
        let mut rows = vec![first];
        while let Some(last) = rows.last()
            && last.end < self.content.len()
            && self.block_at(last.end + 1) == Block::Table
        {
            rows.push(self.line_bounds(last.end + 1));
        }
        rows
    }

    fn put_caret(&mut self, at: usize, cx: &mut Context<Self>) {
        self.selected_range = at..at;
        self.selection_reversed = false;
        cx.emit(RichEvent::Selection);
        cx.notify();
    }

    /// An empty row under the one holding `off`, the caret in its first cell.
    fn add_row(&mut self, off: usize, cx: &mut Context<Self>) {
        let columns = self
            .table_rows(off)
            .iter()
            .map(|r| self.content[r.clone()].split('\t').count())
            .max()
            .unwrap_or(1);
        let end = self.line_bounds(off).end;
        let row = format!("\n{}", "\t".repeat(columns.saturating_sub(1)));
        self.splice(end..end, &row, cx);
        // A row of one empty cell has no character to carry its mark.
        cx.emit(RichEvent::SetBlock {
            at: end + 1,
            block: Block::Table,
        });
        self.put_caret(end + 1, cx);
    }

    pub(in crate::input) fn table_next(
        &mut self,
        _: &TableNext,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cur = self.cursor_offset();
        if self.block_at(cur) != Block::Table {
            return cx.propagate();
        }
        let (row, cells, here) = self.cells_at(cur);
        if let Some(next) = cells.get(here + 1) {
            self.put_caret(next.end, cx);
        } else if row.end < self.content.len() && self.block_at(row.end + 1) == Block::Table {
            let (_, cells, _) = self.cells_at(row.end + 1);
            self.put_caret(cells[0].end, cx);
        } else {
            self.add_row(cur, cx);
        }
    }

    pub(in crate::input) fn table_previous(
        &mut self,
        _: &TablePrevious,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cur = self.cursor_offset();
        if self.block_at(cur) != Block::Table {
            return cx.propagate();
        }
        let (row, cells, here) = self.cells_at(cur);
        if here > 0 {
            self.put_caret(cells[here - 1].end, cx);
        } else if row.start > 0 && self.block_at(row.start - 1) == Block::Table {
            self.put_caret(row.start - 1, cx);
        }
    }

    /// Enter in a table: a new row, or out of the table from an empty one.
    pub(super) fn table_enter(&mut self, cx: &mut Context<Self>) {
        let cur = self.cursor_offset();
        let row = self.line_bounds(cur);
        if self.content[row.clone()].chars().all(|c| c == '\t') {
            self.splice(row.clone(), "", cx);
            cx.emit(RichEvent::SetBlock {
                at: row.start,
                block: Block::Paragraph,
            });
        } else {
            self.add_row(cur, cx);
        }
    }

    /// Backspace at the start of a cell keeps the table's shape. True when handled.
    pub(super) fn table_backspace(&mut self, cx: &mut Context<Self>) -> bool {
        let cur = self.selected_range.start;
        let (row, cells, here) = self.cells_at(cur);
        if cur != cells[here].start {
            return false;
        }
        let empty = self.content[row.clone()].chars().all(|c| c == '\t');
        if empty && row.start > 0 {
            self.splice(row.start - 1..row.end, "", cx);
        } else if cur > 0 && (here > 0 || self.block_at(cur - 1) == Block::Table) {
            self.put_caret(cur - 1, cx);
        } else {
            // The first cell of a table: only an empty table goes.
            return !empty;
        }
        true
    }

    /// Forward delete never joins two cells or rows.
    pub(in crate::input) fn rich_delete(&mut self) -> bool {
        let sel = &self.selected_range;
        if !self.rich || !sel.is_empty() || self.block_at(sel.start) != Block::Table {
            return false;
        }
        matches!(self.content[sel.start..].chars().next(), Some('\t' | '\n'))
    }

    pub(super) fn table_op(&mut self, op: TableOp, cx: &mut Context<Self>) {
        let cur = self.cursor_offset();
        if self.block_at(cur) != Block::Table {
            return;
        }
        let (row, _, column) = self.cells_at(cur);
        match op {
            TableOp::RowBelow => self.add_row(cur, cx),
            TableOp::DeleteRow => {
                let range = if row.start > 0 {
                    row.start - 1..row.end
                } else {
                    row.start..(row.end + 1).min(self.content.len())
                };
                self.splice(range, "", cx);
            }
            TableOp::ColumnLeft | TableOp::ColumnRight => {
                let after = op == TableOp::ColumnRight;
                let rows = self.table_rows(cur);
                let first = rows[0].start;
                let mine = rows.iter().position(|r| r.start == row.start).unwrap_or(0);
                // From the bottom up, so the rows above keep their offsets.
                for r in rows.into_iter().rev() {
                    let cells = cells_of(&self.content[r.clone()], r.start);
                    match cells.get(column) {
                        Some(c) => {
                            let at = if after { c.end } else { c.start };
                            self.splice(at..at, "\t", cx);
                        }
                        None => {
                            let more = column + usize::from(after) + 1 - cells.len();
                            self.splice(r.end..r.end, &"\t".repeat(more), cx);
                        }
                    }
                }
                // The caret goes into the new cell of its row.
                if let Some(r) = self.table_rows(first).get(mine) {
                    let cells = cells_of(&self.content[r.clone()], r.start);
                    let at = column + usize::from(after);
                    self.put_caret(cells[at.min(cells.len() - 1)].end, cx);
                }
            }
            TableOp::DeleteColumn => {
                let rows = self.table_rows(cur);
                let first = rows[0].start;
                if rows.iter().all(|r| !self.content[r.clone()].contains('\t')) {
                    let end = rows.last().map_or(first, |r| r.end);
                    self.splice(first..end, "", cx);
                    cx.emit(RichEvent::SetBlock {
                        at: first,
                        block: Block::Paragraph,
                    });
                    return;
                }
                let mine = rows.iter().position(|r| r.start == row.start).unwrap_or(0);
                for r in rows.into_iter().rev() {
                    let cells = cells_of(&self.content[r.clone()], r.start);
                    let Some(c) = cells.get(column) else {
                        continue;
                    };
                    let range = if column + 1 < cells.len() {
                        c.start..c.end + 1
                    } else if column > 0 {
                        c.start - 1..c.end
                    } else {
                        c.clone()
                    };
                    self.splice(range, "", cx);
                }
                if let Some(r) = self.table_rows(first).get(mine) {
                    let cells = cells_of(&self.content[r.clone()], r.start);
                    self.put_caret(cells[column.min(cells.len() - 1)].end, cx);
                }
            }
        }
    }

    /// A table of two columns, a header and one row, on the caret's line or under it.
    pub(super) fn insert_table(&mut self, cx: &mut Context<Self>) {
        let line = self.line_bounds(self.cursor_offset());
        if !line.is_empty() {
            self.splice(line.end..line.end, "\n", cx);
        }
        let at = self.cursor_offset();
        let (first, other) = (
            i18n::t(i18n::MAC_UI_COLUMN_ONE),
            i18n::t(i18n::MAC_UI_COLUMN_TWO),
        );
        let table = format!("{first}\t{other}\n\t");
        self.splice(at..at, &table, cx);
        let second = at + table.len() - 1;
        for row in [at, second] {
            cx.emit(RichEvent::SetBlock {
                at: row,
                block: Block::Table,
            });
        }
        self.put_caret(at + first.len(), cx);
    }
}
