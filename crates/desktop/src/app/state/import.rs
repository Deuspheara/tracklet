//! CSV import dialog state: the stages from choosing a file to the report of what was created.
//! Owns: plain data types (no rendering).
use crate::data::{ImportField, Note, Plan, Table};
use gpui::FocusHandle;
use std::sync::Arc;
use uuid::Uuid;

/// The import dialog; it outlives being closed, so a running import carries on and its report
/// can be read again.
pub struct ImportState {
    pub stage: ImportStage,
    /// Team the issues are created in.
    pub team: Uuid,
    pub create_labels: bool,
    /// The open dropdown of the dialog.
    pub menu: Option<ImportMenu>,
    /// Keyboard focus of the dialog (Esc, Cmd-Enter).
    pub focus: FocusHandle,
    /// Bumped whenever what is being computed in the background stops being wanted.
    pub generation: u64,
    /// "Done" was pressed: the next opening starts over.
    pub dismissed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMenu {
    Team,
    /// The property fed by this column.
    Column(usize),
}

pub enum ImportStage {
    Pick { error: Option<String> },
    Reading { file: String },
    Mapping(Box<ImportMapping>),
    Running(ImportProgress),
    Report(Box<ImportReport>),
}

/// A file read and waiting for the go-ahead.
pub struct ImportMapping {
    pub file: String,
    pub table: Arc<Table>,
    /// One entry per column.
    pub columns: Vec<Option<ImportField>>,
    /// The dry run of the current choices; `None` while it is being computed.
    pub plan: Option<Arc<Plan>>,
    /// Some bytes of the file were not readable text.
    pub lossy: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ImportProgress {
    pub done: usize,
    pub total: usize,
    /// Stop after the batch being written.
    pub stop: bool,
}

/// What an import did.
#[derive(Clone, Debug)]
pub struct ImportReport {
    pub file: String,
    /// Issues written, in file order (parents first).
    pub created: Vec<Uuid>,
    /// Labels created for them.
    pub labels: Vec<Uuid>,
    pub planned: usize,
    pub skipped: Vec<(usize, &'static str)>,
    pub notes: Vec<Note>,
    /// Why it ended early.
    pub stopped: Option<String>,
    pub undo: ImportUndo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportUndo {
    No,
    Running,
    /// This many issues were removed again.
    Done(usize),
}
