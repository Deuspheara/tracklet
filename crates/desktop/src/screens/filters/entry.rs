//! Menu rows: `Entry` (+ builder), `Lead`, `Hint`, `Act`, row metrics.
//!
//! Owns: the data model of one menu row and what activating it does.
//! Entry points: [`Entry::new`], [`entry_top`].
//! Depends on: `super::state` types via the prelude, `menus::CtxAct`.
use super::*;

/// Leading glyph of a menu row.
#[derive(Clone)]
pub(crate) enum Lead {
    None,
    Icon(&'static str),
    Status(i64, Hsla),
    Dot(Hsla),
    Avatar(String, bool),
    Prio(i64),
}

#[derive(Clone)]
pub(crate) enum Hint {
    None,
    Key(String),
    Count(usize),
}

/// What activating a menu row does.
#[derive(Clone)]
pub(crate) enum Act {
    Noop,
    Open(Sub),
    /// Toggle a value of the clause the open menu edits.
    Value(FilterField, Val),
    Op(usize, Op),
    /// Send what is picked next into a new group at this path.
    NewGroup(Vec<usize>),
    Ctx(CtxAct),
    DeleteConfirmed,
    #[allow(dead_code)]
    Close,
}

#[derive(Clone)]
pub(crate) struct Entry {
    pub lead: Lead,
    pub label: String,
    pub hint: Hint,
    /// Leading checkbox (multi-value lists).
    pub check: Option<bool>,
    /// Trailing check mark (single-value lists).
    pub mark: bool,
    pub danger: bool,
    pub caret: bool,
    pub sep: bool,
    pub title: bool,
    pub act: Act,
}

impl Entry {
    /// A plain row.
    pub fn new(label: impl Into<String>, act: Act) -> Entry {
        Entry {
            lead: Lead::None,
            label: label.into(),
            hint: Hint::None,
            check: None,
            mark: false,
            danger: false,
            caret: false,
            sep: false,
            title: false,
            act,
        }
    }
    /// Leading glyph.
    pub fn lead(mut self, l: Lead) -> Self {
        self.lead = l;
        self
    }
    /// Trailing key hint.
    pub fn key(mut self, k: &str) -> Self {
        self.hint = Hint::Key(k.into());
        self
    }
    /// Show a submenu caret.
    pub fn caret(mut self) -> Self {
        self.caret = true;
        self
    }
    /// Separator line above the row.
    pub fn sep(mut self) -> Self {
        self.sep = true;
        self
    }
    /// Destructive styling.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    /// Trailing check mark when `on`.
    pub fn mark(mut self, on: bool) -> Self {
        self.mark = on;
        self
    }
    /// Leading checkbox, checked when `on`.
    pub fn check(mut self, on: bool) -> Self {
        self.check = Some(on);
        self
    }
    /// Non-selectable section title row.
    pub fn header(label: impl Into<String>) -> Entry {
        let mut e = Entry::new(label, Act::Noop);
        e.title = true;
        e
    }
    /// Whether the row's key hint is the digit `key`.
    pub(crate) fn numbered(&self, key: &str) -> bool {
        let digit = key.len() == 1 && key.bytes().all(|b| b.is_ascii_digit());
        digit && self.selectable() && matches!(&self.hint, Hint::Key(k) if k == key)
    }
    /// Forget a numeric hint: while a search is typed, digits search.
    pub(crate) fn drop_number(&mut self) {
        if matches!(&self.hint, Hint::Key(k) if k.bytes().all(|b| b.is_ascii_digit())) {
            self.hint = Hint::None;
        }
    }
    pub(crate) fn selectable(&self) -> bool {
        !self.title && !matches!(self.act, Act::Noop)
    }
    /// Row height in px (headers and separators included).
    pub fn height(&self) -> f32 {
        (if self.title { 28. } else { ROW_H }) + if self.sep { 9. } else { 0. }
    }
}

/// Height of one menu row.
pub(crate) const ROW_H: f32 = 32.;

/// Offset of entry `idx` inside the entry list (separators and headers included).
pub(crate) fn entry_top(es: &[Entry], idx: usize) -> f32 {
    es.iter().take(idx).map(Entry::height).sum::<f32>()
        + if es.get(idx).is_some_and(|e| e.sep) {
            9.
        } else {
            0.
        }
}
