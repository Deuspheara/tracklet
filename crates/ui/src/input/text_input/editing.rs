//! Editing behaviour of `TextInput`: key actions (move, select, delete, enter, clipboard, rich
//! toggles), mouse selection and caret / selection updates. Handlers are wired in `layout::render`.
use super::selecting::Unit;
use super::*;

/// Whether a click on a link in text may hand it to the system. Any other scheme can start a
/// program, open a local file or mount a share.
fn may_open(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        ["https", "http", "mailto", "tracklet"]
            .iter()
            .any(|ok| scheme.eq_ignore_ascii_case(ok))
    })
}

impl TextInput {
    pub(in crate::input) fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        self.preferred_x = None;
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }
    pub(in crate::input) fn right(
        &mut self,
        _: &Right,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.preferred_x = None;
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }
    pub(in crate::input) fn vertical(
        &mut self,
        dir: i32,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.multiline {
            cx.propagate(); // single-line inputs let lists/overlays handle up/down
            return;
        }
        let Some(pos) = self.position_for_index(self.cursor_offset()) else {
            return;
        };
        let x = *self.preferred_x.get_or_insert(pos.x);
        let lh = self.lines_lh_at(self.cursor_offset());
        let aim = pos.y + lh * dir as f32 + lh * 0.5;
        let target_y = self.vertical_target(self.cursor_offset(), dir, aim);
        let idx = if target_y < Pixels::ZERO {
            0
        } else {
            self.index_for_local_point(point(x, target_y))
        };
        if select {
            self.select_to(idx, window, cx);
        } else {
            self.move_to(idx, window, cx);
            self.preferred_x = Some(x);
        }
    }
    pub(in crate::input) fn up(&mut self, _: &Up, w: &mut Window, cx: &mut Context<Self>) {
        if self.menu_move(-1, cx) {
            return;
        }
        self.vertical(-1, false, w, cx)
    }
    pub(in crate::input) fn down(&mut self, _: &Down, w: &mut Window, cx: &mut Context<Self>) {
        if self.menu_move(1, cx) {
            return;
        }
        self.vertical(1, false, w, cx)
    }
    pub(in crate::input) fn select_up(
        &mut self,
        _: &SelectUp,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.vertical(-1, true, w, cx)
    }
    pub(in crate::input) fn select_down(
        &mut self,
        _: &SelectDown,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.vertical(1, true, w, cx)
    }
    pub(in crate::input) fn select_left(
        &mut self,
        _: &SelectLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }
    pub(in crate::input) fn select_right(
        &mut self,
        _: &SelectRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }
    pub(in crate::input) fn select_all(
        &mut self,
        _: &SelectAll,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }
    pub(in crate::input) fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.line_start(self.cursor_offset()), window, cx);
    }
    pub(in crate::input) fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.line_end(self.cursor_offset()), window, cx);
    }
    pub(in crate::input) fn backspace(
        &mut self,
        _: &Backspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rich_backspace(cx) {
            return;
        }
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }
    pub(in crate::input) fn delete(
        &mut self,
        _: &Delete,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rich_delete() {
            return;
        }
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }
    pub(in crate::input) fn enter(
        &mut self,
        _: &Enter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rich_enter(window, cx) {
            return;
        }
        // An input method keeps the Enter that ends what it is composing.
        if self.send_on_enter && self.marked_range.take().is_some() {
            cx.notify();
        } else if self.multiline && !self.send_on_enter {
            self.replace_text_in_range(None, "\n", window, cx);
        } else {
            cx.emit(TextInputEvent::Submit);
        }
    }
    pub(in crate::input) fn newline(
        &mut self,
        _: &Newline,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }
    pub(in crate::input) fn submit_now(
        &mut self,
        _: &SubmitNow,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(TextInputEvent::Submit);
    }
    pub(in crate::input) fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
            return;
        }
        cx.emit(TextInputEvent::Cancel);
    }
    pub(in crate::input) fn paste(
        &mut self,
        _: &Paste,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = cx.read_from_clipboard() {
            self.paste_item(item, window, cx);
        }
    }
    /// Insert what is on the clipboard, from the Paste action or the platform's own paste event.
    pub(in crate::input) fn paste_item(
        &mut self,
        item: ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rich_paste(&item, window, cx) {
            return;
        }
        if let Some(text) = item.text() {
            let t = if self.multiline {
                text
            } else {
                text.replace('\n', " ")
            };
            self.replace_text_in_range(None, &t, window, cx);
        }
    }
    pub(in crate::input) fn copy(&mut self, _: &Copy, window: &mut Window, cx: &mut Context<Self>) {
        // Nothing selected here: text selected on the page, while this field kept the keyboard.
        if self.selected_range.is_empty() {
            crate::copy_selection(window, cx);
        } else if !self.secret {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    pub(in crate::input) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() && !self.secret {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }
    pub(in crate::input) fn toggle_bold(
        &mut self,
        _: &ToggleBold,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_mark(Mark::Bold, cx)
    }
    pub(in crate::input) fn toggle_italic(
        &mut self,
        _: &ToggleItalic,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_mark(Mark::Italic, cx)
    }
    pub(in crate::input) fn toggle_code(
        &mut self,
        _: &ToggleCode,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_mark(Mark::Code, cx)
    }
    pub(in crate::input) fn toggle_strike(
        &mut self,
        _: &ToggleStrike,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_mark(Mark::Strike, cx)
    }
    pub(in crate::input) fn toggle_link_action(
        &mut self,
        _: &ToggleLink,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_link(cx)
    }
    pub(in crate::input) fn block_numbered(
        &mut self,
        _: &BlockNumbered,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_block(Block::Numbered, cx)
    }
    pub(in crate::input) fn block_bullet(
        &mut self,
        _: &BlockBullet,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_block(Block::Bullet, cx)
    }
    pub(in crate::input) fn block_todo(
        &mut self,
        _: &BlockTodo,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_block(Block::Todo, cx)
    }
    pub(in crate::input) fn undo_action(
        &mut self,
        _: &Undo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rich {
            cx.emit(RichEvent::Undo);
        } else {
            self.step_history(false, window, cx);
        }
    }
    pub(in crate::input) fn redo_action(
        &mut self,
        _: &Redo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rich {
            cx.emit(RichEvent::Redo);
        } else {
            self.step_history(true, window, cx);
        }
    }

    pub(in crate::input) fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    pub(in crate::input) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        // A drag that starts in a field selects its text, not the page's.
        gpui_base::GlobalState::suppress_text_selection(cx);
        self.menu = None;
        if self.rich
            && let Some(b) = self.last_bounds
        {
            let local = point(event.position.x - b.left(), event.position.y - b.top());
            if self.art_click(local, window, cx) {
                return;
            }
            if let Some(hit) = self.checkbox_hit(local) {
                cx.emit(RichEvent::SetBlock {
                    at: hit.0,
                    block: if hit.1 == Block::Done {
                        Block::Todo
                    } else {
                        Block::Done
                    },
                });
                return;
            }
            if event.modifiers.platform {
                let idx = self.index_for_mouse_position(event.position);
                if let Some(url) = self
                    .runs
                    .iter()
                    .find(|r| r.range.start <= idx && idx < r.range.end)
                    .and_then(|r| r.attrs.link.clone())
                {
                    // A link other people wrote: web, mail and app addresses only.
                    if may_open(&url) {
                        cx.open_url(&url);
                    } else if let Some((id, _)) = model::embed::parse_image_url(&url)
                        && let Some(file) = crate::input::rich_file(cx, id)
                    {
                        (file.open)(cx);
                    }
                    return;
                }
            }
        }
        self.is_selecting = true;
        self.drag_from = None;
        let idx = self.index_for_mouse_position(event.position);
        if event.click_count >= 3 {
            self.select_unit(Unit::Line, idx, window, cx);
        } else if event.click_count == 2 {
            self.select_unit(Unit::Word, idx, window, cx);
        } else if event.modifiers.shift {
            self.select_to(idx, window, cx);
        } else {
            self.move_to(idx, window, cx)
        }
    }
    pub(in crate::input) fn on_mouse_up(
        &mut self,
        _: &MouseUpEvent,
        _w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = false;
        self.finish_resize(cx);
    }
    pub(in crate::input) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag_resize(event.position.x, cx) {
            return;
        }
        if self.is_selecting {
            let at = self.index_for_mouse_position(event.position);
            match self.drag_from.clone() {
                Some((unit, first)) => self.drag_units(unit, first, at, window, cx),
                None => self.select_to(at, window, cx),
            }
        }
    }

    pub(in crate::input) fn move_to(
        &mut self,
        offset: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.typing.clear();
        window.notify_text_selection_changed(&self.focus_handle);
        if self.rich {
            self.refresh_menu(None, cx);
            cx.emit(RichEvent::Selection);
        }
        cx.notify()
    }
    /// Caret byte offset (selection end).
    pub fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }
    pub(in crate::input) fn select_to(
        &mut self,
        offset: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        if self.rich {
            cx.emit(RichEvent::Selection);
        }
        cx.notify()
    }
}
