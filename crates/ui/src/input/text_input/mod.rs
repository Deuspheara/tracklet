//! The `TextInput` entity: struct, constructors and public API (text, focus, change events).
//! Submodules: `editing` (key actions, caret, selection, mouse), `words` (word, line and
//! document keys), `selecting` (mouse selection by word or line), `ime` (UTF-16 conversion and
//! `EntityInputHandler`), `history` (plain-text undo), `a11y` / `a11y_text` (what a screen reader
//! is told), `blink` (the caret), `layout` (geometry, `Element`, `Render`). Rich text lives in `super::rich`.
//! Entry points: `TextInput::new`, `new_rich`, `set_text`, `text`, `focus`; events in `super::TextInputEvent`.
use super::*;

mod a11y;
mod a11y_text;
mod blink;
mod editing;
mod history;
mod ime;
mod layout;
mod selecting;
mod words;

pub(in crate::input) type Lines = Rc<RefCell<Vec<LineBox>>>;

/// Single- or multi-line text entity (optionally rich-text).
pub struct TextInput {
    pub(in crate::input) focus_handle: FocusHandle,
    pub(in crate::input) content: SharedString,
    pub(in crate::input) placeholder: SharedString,
    pub(in crate::input) multiline: bool,
    /// Single-line editing semantics (no hard breaks) but soft-wrapped to the available width.
    pub(in crate::input) wrap: bool,
    /// Enter sends a multi-line field (a message box); Shift-Enter still breaks the line.
    pub(in crate::input) send_on_enter: bool,
    /// A token or password: drawn as `*`, never copied or read out.
    pub(in crate::input) secret: bool,
    pub(in crate::input) selected_range: Range<usize>,
    pub(in crate::input) selection_reversed: bool,
    pub(in crate::input) marked_range: Option<Range<usize>>,
    pub(in crate::input) lines: Lines,
    pub(in crate::input) last_bounds: Option<Bounds<Pixels>>,
    pub(in crate::input) line_height: Pixels,
    pub(in crate::input) is_selecting: bool,
    /// The word or line a drag started from (double / triple click): it then grows by that unit.
    pub(in crate::input) drag_from: Option<(selecting::Unit, Range<usize>)>,
    pub(in crate::input) blink: blink::Blink,
    /// What a screen reader calls the field, when the placeholder is not it.
    pub(in crate::input) name: Option<SharedString>,
    pub(in crate::input) preferred_x: Option<Pixels>,
    pub(in crate::input) _blur: Option<gpui::Subscription>,
    /// Undo / redo steps of a plain input.
    pub(in crate::input) history: history::History,
    // rich text state (see `rich/`)
    pub(in crate::input) rich: bool,
    pub(in crate::input) runs: Vec<Run>,
    pub(in crate::input) blocks: Vec<Block>,
    pub(in crate::input) typing: Vec<(Mark, bool)>,
    pub(in crate::input) remote: Vec<RemoteCursor>,
    pub(in crate::input) candidates: Vec<MentionCandidate>,
    pub(in crate::input) menu: Option<rich::MenuState>,
    /// Window-space box of the caret as last painted (what the slash / mention menu hangs from).
    pub(in crate::input) caret: Option<Bounds<Pixels>>,
    pub(in crate::input) menu_scroll: gpui::ScrollHandle,
    /// Collapsible sections folded away here (by their order in the text; not stored).
    pub(in crate::input) folded: std::collections::BTreeSet<usize>,
    /// The image whose corner is being dragged.
    pub(in crate::input) resizing: Option<rich::Resizing>,
}

impl TextInput {
    /// New input with placeholder text; `multiline` allows hard line breaks.
    pub fn new(
        cx: &mut Context<Self>,
        placeholder: impl Into<SharedString>,
        multiline: bool,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        TextInput {
            focus_handle,
            content: "".into(),
            placeholder: placeholder.into(),
            multiline,
            wrap: false,
            send_on_enter: false,
            secret: false,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            lines: Rc::new(RefCell::new(vec![])),
            last_bounds: None,
            line_height: px(18.),
            is_selecting: false,
            drag_from: None,
            blink: Default::default(),
            name: None,
            preferred_x: None,
            _blur: None,
            history: Default::default(),
            rich: false,
            runs: vec![],
            blocks: vec![],
            typing: vec![],
            remote: vec![],
            candidates: vec![],
            menu: None,
            caret: None,
            menu_scroll: gpui::ScrollHandle::new(),
            folded: Default::default(),
            resizing: None,
        }
    }

    /// Soft-wrap a single-line input to its width (long titles) without allowing hard breaks.
    pub fn wrapping(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// A message box: Enter submits, Shift-Enter breaks the line.
    pub fn sending_on_enter(mut self) -> Self {
        self.send_on_enter = true;
        self
    }

    /// A single-line field for a token or password: its text shows as `*`, is not copied or cut,
    /// and is not read out.
    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    /// The text as it may be shown: masked byte for byte in a secret field, so offsets hold.
    pub(in crate::input) fn shown(&self) -> SharedString {
        if self.secret {
            "*".repeat(self.content.len()).into()
        } else {
            self.content.clone()
        }
    }

    /// Change what the empty field says.
    pub fn set_placeholder(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        if self.placeholder != text {
            self.placeholder = text;
            cx.notify();
        }
    }

    /// Make the input a stop of Tab navigation (forms whose fields Tab walks through).
    pub fn tab_stop(mut self) -> Self {
        self.focus_handle = self.focus_handle.clone().tab_stop(true);
        self
    }

    /// A rich-text editor: marks, blocks, Markdown shortcuts, slash and mention menus.
    pub fn new_rich(cx: &mut Context<Self>, placeholder: impl Into<SharedString>) -> Self {
        let mut t = Self::new(cx, placeholder, true);
        t.rich = true;
        t
    }

    /// Current plain text.
    pub fn text(&self) -> &str {
        &self.content
    }

    /// Whether the caret stands after the last character.
    pub fn cursor_at_end(&self) -> bool {
        self.selected_range.end >= self.content.len()
    }

    /// Replace the whole content programmatically (does not emit `Changed`).
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if text != self.content.as_ref() {
            // Someone else's text: undoing must not bring the previous one back.
            self.history = Default::default();
        }
        self.content = text.to_string().into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.marked_range = None;
        self.runs.clear();
        self.blocks.clear();
        self.typing.clear();
        self.menu = None;
        self.folded.clear();
        self.resizing = None;
        cx.notify();
    }

    /// Move keyboard focus to the input.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }
    /// Whether the input holds window focus.
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    pub(in crate::input) fn emit_change(
        &mut self,
        replaced: Range<usize>,
        with: &str,
        cx: &mut Context<Self>,
    ) {
        let at = replaced.start;
        cx.emit(TextInputEvent::Changed {
            replaced,
            with: with.to_string(),
        });
        if self.rich && !with.is_empty() && !self.typing.is_empty() {
            for (mark, on) in std::mem::take(&mut self.typing) {
                cx.emit(RichEvent::Format {
                    range: at..at + with.len(),
                    mark,
                    on,
                });
            }
        }
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
