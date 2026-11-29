//! CSV text (RFC 4180, as spreadsheets write it): bounded parsing of untrusted files and
//! writing that a spreadsheet will not run as formulas.
//!
//! Owns: `Table`, `CsvError`, `decode`, `parse`, `write_row`, `guard`, `unguard`, the limits.
//! Not allowed: I/O, state.
//! Invariant: `unguard(guard(s)) == s` for every string.
use std::borrow::Cow;

/// Largest file read.
pub const MAX_FILE_BYTES: u64 = 20 << 20;
/// Most data rows of one import.
pub const MAX_ROWS: usize = 20_000;
/// Most columns.
pub const MAX_COLUMNS: usize = 100;
/// Longest cell kept, in characters; the rest of a longer one is dropped and counted.
pub const MAX_CELL: usize = 200_000;

/// A parsed file: the header row and the data rows, each padded to the header's width.
#[derive(Debug, Default, PartialEq)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Cells cut at `MAX_CELL`.
    pub truncated_cells: usize,
}

/// Why a file cannot be read as a table.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum CsvError {
    Empty,
    Binary,
    TooManyRows,
    TooManyColumns,
    /// A quoted value starting on this line never ends.
    UnterminatedQuote(usize),
}

impl std::fmt::Display for CsvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CsvError::Empty => write!(f, "The file has no rows to import"),
            CsvError::Binary => write!(f, "This is not a text file"),
            CsvError::TooManyRows => write!(
                f,
                "The file has more than {MAX_ROWS} rows; split it and import the parts"
            ),
            CsvError::TooManyColumns => {
                write!(f, "The file has more than {MAX_COLUMNS} columns")
            }
            CsvError::UnterminatedQuote(line) => {
                write!(f, "A quoted value starting on line {line} is never closed")
            }
        }
    }
}

/// The text of a file: UTF-8 (with or without a byte order mark) or UTF-16 with one. The flag
/// says some bytes were unreadable and replaced.
pub fn decode(bytes: &[u8]) -> (String, bool) {
    let utf16 = |rest: &[u8], big: bool| {
        let units = rest.chunks(2).map(|c| {
            let pair = [c[0], c.get(1).copied().unwrap_or(0)];
            if big {
                u16::from_be_bytes(pair)
            } else {
                u16::from_le_bytes(pair)
            }
        });
        let mut lossy = !rest.len().is_multiple_of(2);
        let text = char::decode_utf16(units)
            .map(|c| {
                c.unwrap_or_else(|_| {
                    lossy = true;
                    char::REPLACEMENT_CHARACTER
                })
            })
            .collect();
        (text, lossy)
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, false),
        [0xfe, 0xff, rest @ ..] => utf16(rest, true),
        _ => {
            let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
            match std::str::from_utf8(bytes) {
                Ok(s) => (s.to_string(), false),
                Err(_) => (String::from_utf8_lossy(bytes).into_owned(), true),
            }
        }
    }
}

/// The separator the header line uses most: comma, semicolon or tab.
fn delimiter(text: &str) -> char {
    let mut counts = [(',', 0usize), (';', 0), ('\t', 0)];
    let mut quoted = false;
    for c in text.chars().take(MAX_CELL) {
        match c {
            '"' => quoted = !quoted,
            '\n' | '\r' if !quoted => break,
            c if !quoted => {
                if let Some(found) = counts.iter_mut().find(|(d, _)| *d == c) {
                    found.1 += 1;
                }
            }
            _ => {}
        }
    }
    // The comma wins ties (and a single column).
    let best = counts.iter().rev().max_by_key(|(_, n)| *n);
    best.map_or(',', |(d, _)| *d)
}

#[derive(Default)]
struct Builder {
    row: Vec<String>,
    cell: String,
    cell_chars: usize,
    cut: bool,
    table: Table,
}

impl Builder {
    fn push(&mut self, c: char) {
        if self.cell_chars < MAX_CELL {
            self.cell.push(c);
            self.cell_chars += 1;
        } else {
            self.cut = true;
        }
    }

    fn end_cell(&mut self) -> Result<(), CsvError> {
        if self.row.len() >= MAX_COLUMNS {
            return Err(CsvError::TooManyColumns);
        }
        self.table.truncated_cells += usize::from(self.cut);
        self.row.push(std::mem::take(&mut self.cell));
        (self.cell_chars, self.cut) = (0, false);
        Ok(())
    }

    fn end_row(&mut self) -> Result<(), CsvError> {
        self.end_cell()?;
        let row = std::mem::take(&mut self.row);
        // Blank lines carry nothing.
        if row.iter().all(|c| c.trim().is_empty()) {
            return Ok(());
        }
        if self.table.headers.is_empty() {
            self.table.headers = row.iter().map(|h| h.trim().to_string()).collect();
        } else if self.table.rows.len() >= MAX_ROWS {
            return Err(CsvError::TooManyRows);
        } else {
            let mut row = row;
            row.resize(self.table.headers.len(), String::new());
            self.table.rows.push(row);
        }
        Ok(())
    }
}

/// Parse `text` into a header row and data rows.
pub fn parse(text: &str) -> Result<Table, CsvError> {
    if text.contains('\0') {
        return Err(CsvError::Binary);
    }
    let sep = delimiter(text);
    let mut b = Builder::default();
    let mut chars = text.chars().peekable();
    let (mut quoted, mut line, mut opened) = (false, 1usize, 1usize);
    // At the start of a cell, where a quote opens a quoted value.
    let mut fresh = true;
    while let Some(c) = chars.next() {
        if c == '\n' {
            line += 1;
        }
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    b.push('"');
                }
                '"' => quoted = false,
                c => b.push(c),
            }
            continue;
        }
        match c {
            '"' if fresh => {
                (quoted, opened, fresh) = (true, line, false);
            }
            c if c == sep => {
                b.end_cell()?;
                fresh = true;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                    line += 1;
                }
                b.end_row()?;
                fresh = true;
            }
            c => {
                b.push(c);
                fresh = false;
            }
        }
    }
    if quoted {
        return Err(CsvError::UnterminatedQuote(opened));
    }
    if !fresh || !b.row.is_empty() {
        b.end_row()?;
    }
    if b.table.rows.is_empty() {
        return Err(CsvError::Empty);
    }
    Ok(b.table)
}

/// Whether a spreadsheet could read a cell starting with `c` as a formula.
fn triggers(c: char) -> bool {
    matches!(
        c,
        '=' | '+' | '-' | '@' | '\t' | '\r' | '\n' | '＝' | '＋' | '－' | '＠'
    )
}

fn needs_guard(s: &str) -> bool {
    s.trim_start_matches('\'').starts_with(triggers)
}

/// `value` as a cell a spreadsheet shows instead of running: a leading apostrophe goes in front
/// of anything that starts like a formula (OWASP "CSV injection").
pub fn guard(value: &str) -> Cow<'_, str> {
    if needs_guard(value) {
        Cow::Owned(format!("'{value}"))
    } else {
        Cow::Borrowed(value)
    }
}

/// Undo `guard` on an imported cell.
pub fn unguard(cell: &str) -> &str {
    match cell.strip_prefix('\'') {
        Some(rest) if needs_guard(rest) => rest,
        _ => cell,
    }
}

/// Append one row: every cell guarded and quoted, so no separator or locale can split a value
/// into a cell of its own.
pub fn write_row<S: AsRef<str>>(out: &mut String, cells: &[S]) {
    for (i, cell) in cells.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&guard(cell.as_ref()).replace('"', "\"\""));
        out.push('"');
    }
    out.push_str("\r\n");
}

/// A one-line value: control characters and line breaks become single spaces.
pub fn clean_line(s: &str) -> String {
    let spaced: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A multi-line value: `\n` line breaks, tabs kept, other control characters dropped.
pub fn clean_text(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// 0 none, 1 urgent .. 4 low; `None` when the cell says something else.
pub fn priority(s: &str) -> Option<i64> {
    Some(match s.trim().to_lowercase().as_str() {
        "" | "no priority" | "none" | "0" => 0,
        "urgent" | "1" | "p0" => 1,
        "high" | "2" | "p1" => 2,
        "medium" | "normal" | "3" | "p2" => 3,
        "low" | "4" | "p3" => 4,
        _ => return None,
    })
}

/// A number of points, or a T-shirt size as the values 1..=5.
pub fn estimate(s: &str) -> Option<i64> {
    let s = s.trim();
    let size = ["xs", "s", "m", "l", "xl"]
        .iter()
        .position(|x| s.eq_ignore_ascii_case(x));
    if let Some(i) = size {
        return Some(i as i64 + 1);
    }
    let whole = s.strip_suffix(".0").unwrap_or(s);
    whole.parse().ok().filter(|n| (0..=1000).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Vec<String>> {
        parse(text).unwrap().rows
    }

    #[test]
    fn quotes_separators_and_line_endings() {
        let t =
            parse("Title,Description\r\n\"a, b\",\"say \"\"hi\"\"\nthere\"\r\n\r\nc,\n").unwrap();
        assert_eq!(t.headers, ["Title", "Description"]);
        assert_eq!(t.rows, [["a, b", "say \"hi\"\nthere"], ["c", ""]]);
        // old Mac line endings, no final newline, short and long rows
        assert_eq!(rows("a,b\r1\r2,3,4"), [["1", ""], ["2", "3"]]);
        // a quote in the middle of a value is just a character
        assert_eq!(rows("a\n5\" pipe"), [["5\" pipe"]]);
    }

    #[test]
    fn semicolons_and_tabs_are_recognised() {
        assert_eq!(rows("a;b\n1,5;2"), [["1,5", "2"]]);
        assert_eq!(rows("a\tb\n1\t2"), [["1", "2"]]);
        assert_eq!(rows("\"x;y\",b\n1,2"), [["1", "2"]]);
    }

    #[test]
    fn hostile_files_are_refused_or_bounded() {
        assert_eq!(parse(""), Err(CsvError::Empty));
        assert_eq!(parse("a,b\n"), Err(CsvError::Empty));
        assert_eq!(parse("a\n\0"), Err(CsvError::Binary));
        assert_eq!(parse("a\n\"open\n\n"), Err(CsvError::UnterminatedQuote(2)));
        assert_eq!(
            parse(&format!("a\n{}", ",".repeat(MAX_COLUMNS))),
            Err(CsvError::TooManyColumns)
        );
        assert_eq!(
            parse(&format!("a\n{}", "x\n".repeat(MAX_ROWS + 1))),
            Err(CsvError::TooManyRows)
        );
        let long = parse(&format!("a\n{}", "x".repeat(MAX_CELL + 10))).unwrap();
        assert_eq!(long.rows[0][0].len(), MAX_CELL);
        assert_eq!(long.truncated_cells, 1);
    }

    #[test]
    fn encodings() {
        assert_eq!(decode(b"\xef\xbb\xbfa"), ("a".into(), false));
        assert_eq!(decode(b"\xff\xfea\0"), ("a".into(), false));
        assert_eq!(decode(b"\xfe\xff\0a"), ("a".into(), false));
        let (text, lossy) = decode(b"caf\xe9");
        assert!(lossy && text.starts_with("caf"));
    }

    #[test]
    fn formulas_are_defused_and_come_back_unchanged() {
        for bad in [
            "=1+1",
            "+1",
            "-2",
            "@SUM(A1)",
            "\t=x",
            "\r=x",
            "\n=x",
            "＝1",
            "'=already",
            "''-x",
        ] {
            let g = guard(bad);
            assert!(g.starts_with('\''), "{bad:?}");
            assert_eq!(unguard(&g), bad);
        }
        for fine in ["", "a=b", "'quoted'", "1-2", " =x", "'"] {
            assert_eq!(guard(fine), fine);
            assert_eq!(unguard(fine), fine);
        }
        let mut out = String::new();
        write_row(&mut out, &["=HYPERLINK(\"x\")", "a;=b"]);
        assert_eq!(out, "\"'=HYPERLINK(\"\"x\"\")\",\"a;=b\"\r\n");
        let back = parse(&format!("h,i\r\n{out}")).unwrap();
        assert_eq!(unguard(&back.rows[0][0]), "=HYPERLINK(\"x\")");
    }
}
