//! Text input module: single- or multi-line, wrapped, grapheme-aware, IME-capable `TextInput`
//! (adapted from GPUI's `input` example) plus rich-text editing.
//! Owns: key actions + bindings (`init`), event enums, re-exports. Entry points: `TextInput`,
//! `TextInputEvent`, `RichEvent`, `rich_read`. Files: `text_input.rs` (entity), `rich/` (marks,
//! blocks, shortcuts, menu, render, presence), `tests.rs`.
use crate::theme::theme;
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, KeyBinding,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill,
    point, prelude::*, px, relative, size,
};
mod rich;
mod text_input;
pub use text_input::TextInput;
#[cfg(test)]
mod tests;
use model::richtext::{Block, Mark, Mention, Run};
pub use rich::{
    FONT_MONO, LineBox, MentionCandidate, Picture, RemoteCursor, RichFile, rich_file, rich_image,
    rich_read, set_rich_file, set_rich_image,
};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use unicode_segmentation::UnicodeSegmentation;

actions!(
    text_input,
    [
        TableNext,
        TablePrevious,
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Enter,
        Newline,
        SubmitNow,
        Escape,
        WordLeft,
        WordRight,
        ShowCharacterPalette,
        ToggleBold,
        ToggleItalic,
        ToggleCode,
        ToggleStrike,
        ToggleLink,
        BlockNumbered,
        BlockBullet,
        BlockTodo,
        Undo,
        Redo,
        SelectWordLeft,
        SelectWordRight,
        SelectHome,
        SelectEnd,
        DocStart,
        DocEnd,
        SelectDocStart,
        SelectDocEnd,
        DeleteWordLeft,
        DeleteWordRight,
        DeleteToLineStart
    ]
);

/// Bind the `TextInput` and `RichText` key contexts.
pub fn init(cx: &mut App) {
    let ctx = Some("TextInput");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, ctx),
        KeyBinding::new("delete", Delete, ctx),
        KeyBinding::new("left", Left, ctx),
        KeyBinding::new("right", Right, ctx),
        KeyBinding::new("up", Up, ctx),
        KeyBinding::new("down", Down, ctx),
        KeyBinding::new("shift-left", SelectLeft, ctx),
        KeyBinding::new("shift-right", SelectRight, ctx),
        KeyBinding::new("shift-up", SelectUp, ctx),
        KeyBinding::new("shift-down", SelectDown, ctx),
        KeyBinding::new("cmd-a", SelectAll, ctx),
        KeyBinding::new("ctrl-a", SelectAll, ctx),
        KeyBinding::new("home", Home, ctx),
        KeyBinding::new("end", End, ctx),
        KeyBinding::new("cmd-left", Home, ctx),
        KeyBinding::new("cmd-right", End, ctx),
        KeyBinding::new("alt-left", WordLeft, ctx),
        KeyBinding::new("alt-right", WordRight, ctx),
        KeyBinding::new("alt-shift-left", SelectWordLeft, ctx),
        KeyBinding::new("alt-shift-right", SelectWordRight, ctx),
        KeyBinding::new("shift-home", SelectHome, ctx),
        KeyBinding::new("cmd-shift-left", SelectHome, ctx),
        KeyBinding::new("shift-end", SelectEnd, ctx),
        KeyBinding::new("cmd-shift-right", SelectEnd, ctx),
        KeyBinding::new("cmd-up", DocStart, ctx),
        KeyBinding::new("cmd-down", DocEnd, ctx),
        KeyBinding::new("cmd-shift-up", SelectDocStart, ctx),
        KeyBinding::new("cmd-shift-down", SelectDocEnd, ctx),
        KeyBinding::new("alt-backspace", DeleteWordLeft, ctx),
        KeyBinding::new("alt-delete", DeleteWordRight, ctx),
        KeyBinding::new("cmd-backspace", DeleteToLineStart, ctx),
        KeyBinding::new("cmd-c", Copy, ctx),
        KeyBinding::new("cmd-x", Cut, ctx),
        KeyBinding::new("ctrl-c", Copy, ctx),
        KeyBinding::new("ctrl-x", Cut, ctx),
        KeyBinding::new("enter", Enter, ctx),
        KeyBinding::new("shift-enter", Newline, ctx),
        KeyBinding::new("cmd-enter", SubmitNow, ctx),
        KeyBinding::new("ctrl-enter", SubmitNow, ctx),
        KeyBinding::new("escape", Escape, ctx),
        // Rich editors undo in their document, plain inputs in their own history.
        KeyBinding::new("cmd-z", Undo, ctx),
        KeyBinding::new("cmd-shift-z", Redo, ctx),
        KeyBinding::new("ctrl-z", Undo, ctx),
        KeyBinding::new("ctrl-shift-z", Redo, ctx),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, ctx),
    ]);
    // A browser hands the clipboard only to its own paste event (`EntityInputHandler::paste`),
    // which a handled ⌘V would suppress.
    #[cfg(not(target_family = "wasm"))]
    cx.bind_keys([
        KeyBinding::new("cmd-v", Paste, ctx),
        KeyBinding::new("ctrl-v", Paste, ctx),
    ]);
    // Rich-text editors only (key context `RichText`).
    let rc = Some("RichText");
    cx.bind_keys([
        KeyBinding::new("cmd-b", ToggleBold, rc),
        KeyBinding::new("cmd-i", ToggleItalic, rc),
        KeyBinding::new("cmd-e", ToggleCode, rc),
        KeyBinding::new("cmd-k", ToggleLink, rc),
        KeyBinding::new("cmd-shift-x", ToggleStrike, rc),
        KeyBinding::new("cmd-shift-7", BlockNumbered, rc),
        KeyBinding::new("cmd-shift-8", BlockBullet, rc),
        KeyBinding::new("cmd-shift-9", BlockTodo, rc),
        KeyBinding::new("ctrl-b", ToggleBold, rc),
        KeyBinding::new("ctrl-i", ToggleItalic, rc),
    ]);
    // With the caret in a table, Tab walks its cells instead of leaving the editor.
    let tc = Some("TableCell");
    cx.bind_keys([
        KeyBinding::new("tab", TableNext, tc),
        KeyBinding::new("shift-tab", TablePrevious, tc),
    ]);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextInputEvent {
    /// Content changed; `edit` is the replaced byte range in the *previous* text and its replacement.
    Changed {
        replaced: Range<usize>,
        with: String,
    },
    Submit,
    Cancel,
    Blur,
}
impl EventEmitter<TextInputEvent> for TextInput {}
/// Rich-text events (only emitted by inputs with `set_rich(true)`), kept apart from
/// [`TextInputEvent`] so plain inputs' subscribers are unaffected. Byte offsets refer to the
/// text as it is when the event is delivered; events arrive in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RichEvent {
    /// Apply/remove an inline mark on a byte range of the current text.
    Format {
        range: Range<usize>,
        mark: Mark,
        on: bool,
    },
    /// Set the block of the line starting at byte `at`.
    SetBlock {
        at: usize,
        block: Block,
    },
    /// A mention was picked: mark `range` (bytes of the current text).
    MentionAdded {
        range: Range<usize>,
        mention: Mention,
    },
    /// Cmd-K on a selection with no URL on the clipboard: the app may prompt for a link.
    LinkRequest(Range<usize>),
    Undo,
    Redo,
    /// Caret or selection moved (presence).
    Selection,
    /// Attachments hook: an image was pasted.
    PasteImage {
        bytes: Vec<u8>,
        format: String,
    },
    /// Attachments hook: files were pasted or dropped.
    DropFiles(Vec<std::path::PathBuf>),
    /// "Image" was chosen: the app asks for a file and inserts it.
    PickImage,
}
impl EventEmitter<RichEvent> for TextInput {}
