//! Searchable emoji picker: the body of an `anchored_popover` (host wraps it in
//! `popover_shell(EMOJI_PICKER_W, ..)`).
//! Props: recent emoji (first section), marked emoji (already chosen by the viewer, accented).
//! States: browsing (recents then categories), searching (one ranked block), no match; one cursor
//! for keys and pointer, shown with the menu fill and named in the footer.
//! Keys: typing filters; arrows move in the grid; Home / End jump; Tab / Shift-Tab step; Enter
//! picks; Esc dismisses. The search field is a `TextInput`, so no app shortcut runs under it.
//! Focus: the entity is `Focusable` (its search field); losing focus dismisses. The host focuses
//! it on open and restores the previous focus.
//! Assistive technology: a list called "Emoji" of options called by the emoji's name.
//! Entry points: `EmojiPicker` (events: `EmojiPickerEvent`), `emoji_name`.
//! Not allowed: knowing what is being reacted to.
mod data;
mod grid;
mod search;

pub use search::emoji_name;

use super::list_semantics::{list_box, list_option};
use super::scrollbar::ScrollbarExt as _;
use crate::i18n;
use crate::input::{self, TextInput, TextInputEvent};
use crate::theme::theme;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton,
    ScrollHandle, SharedString, Subscription, Window, div, px,
};
use grid::{COLUMNS, Move, step};
use search::{Section, sections};

const CELL: f32 = 32.;
const PAD: f32 = 6.;
const LIST_H: f32 = 232.;

/// Width of the popover shell holding the picker (grid, padding and the shell's own frame).
pub const EMOJI_PICKER_W: f32 = CELL * COLUMNS as f32 + 2. * PAD + 10.;

/// What the picker tells its host.
#[derive(Clone, Debug, PartialEq)]
pub enum EmojiPickerEvent {
    /// The viewer chose this emoji.
    Pick(SharedString),
    /// Esc, or focus went elsewhere: close without a choice.
    Dismiss,
}

/// See the module docs.
pub struct EmojiPicker {
    input: Entity<TextInput>,
    recent: Vec<SharedString>,
    marked: Vec<SharedString>,
    sections: Vec<Section>,
    /// Flat index of the cursor cell.
    sel: usize,
    scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl EventEmitter<EmojiPickerEvent> for EmojiPicker {}

/// The picker's focus is its search field's: `window.focus(&picker.focus_handle(cx), cx)`.
impl Focusable for EmojiPicker {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl EmojiPicker {
    /// A picker whose first section is `recent`; `marked` emoji are drawn as already chosen.
    pub fn new(
        recent: Vec<SharedString>,
        marked: Vec<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::forget_choice("emoji");
        let input = cx.new(|cx| TextInput::new(cx, i18n::t(i18n::MAC_UI_SEARCH_EMOJI), false));
        let typed = cx.subscribe(&input, |this, _, ev: &TextInputEvent, cx| match ev {
            TextInputEvent::Changed { .. } => this.refilter(cx),
            TextInputEvent::Submit => this.pick(this.sel, cx),
            TextInputEvent::Cancel => cx.emit(EmojiPickerEvent::Dismiss),
            TextInputEvent::Blur => {}
        });
        let handle = input.read(cx).focus_handle(cx);
        // Only focus moving elsewhere in the app dismisses, not switching to another window.
        let blur = cx.on_blur(&handle, window, |_, window, cx| {
            if window.is_window_active() {
                cx.emit(EmojiPickerEvent::Dismiss)
            }
        });
        // Tab moves the grid cursor: the app-wide handler has moved focus by now, take it back.
        let this = cx.weak_entity();
        let tab = cx.intercept_keystrokes(move |ev, window, cx| {
            let m = ev.keystroke.modifiers;
            if ev.keystroke.key != "tab" || m.control || m.alt || m.platform {
                return;
            }
            let to = if m.shift { Move::Left } else { Move::Right };
            let _ = this.update(cx, |p, cx| {
                window.focus(&p.focus_handle(cx), cx);
                p.go(to, cx);
            });
            crate::modality::note_key();
            cx.stop_propagation();
        });
        let sections = sections("", &recent);
        EmojiPicker {
            input,
            recent,
            marked,
            sections,
            sel: 0,
            scroll: ScrollHandle::new(),
            _subs: vec![typed, blur, tab],
        }
    }

    /// Whether the search field holds focus.
    pub fn is_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.input.read(cx).is_focused(window)
    }

    /// The search text.
    pub fn query(&self, cx: &gpui::App) -> String {
        self.input.read(cx).text().to_string()
    }

    /// Replace the search text (programmatic hosts and captures).
    pub fn set_query(&mut self, q: &str, cx: &mut Context<Self>) {
        self.input.update(cx, |i, cx| i.set_text(q, cx));
        self.refilter(cx);
    }

    /// The emoji under the cursor.
    pub fn current(&self) -> Option<SharedString> {
        self.at(self.sel)
    }

    fn at(&self, i: usize) -> Option<SharedString> {
        self.sections
            .iter()
            .flat_map(|s| s.emoji.iter())
            .nth(i)
            .cloned()
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        self.sections = sections(self.input.read(cx).text(), &self.recent);
        self.sel = 0;
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// Cells in each grid row, top to bottom.
    fn rows(&self) -> Vec<usize> {
        self.sections
            .iter()
            .flat_map(|s| s.emoji.chunks(COLUMNS).map(<[_]>::len))
            .collect()
    }

    /// Index, among the list's children (headers and rows), of the row holding cell `i`.
    fn child_of(&self, i: usize) -> usize {
        let (mut child, mut seen) = (0, 0);
        for s in &self.sections {
            child += 1; // header
            for row in s.emoji.chunks(COLUMNS) {
                if i < seen + row.len() {
                    // The very first row scrolls its header into view too.
                    return if seen == 0 { 0 } else { child };
                }
                seen += row.len();
                child += 1;
            }
        }
        0
    }

    fn go(&mut self, m: Move, cx: &mut Context<Self>) {
        self.sel = step(&self.rows(), self.sel, m);
        self.scroll.scroll_to_item(self.child_of(self.sel));
        cx.notify();
    }

    fn pick(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(e) = self.at(i) {
            cx.emit(EmojiPickerEvent::Pick(e));
        }
    }

    fn render_cell(&self, i: usize, emoji: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let c = t.colors;
        let marked = self.marked.contains(&emoji);
        let name = emoji_name(&emoji).map_or_else(|| emoji.clone(), SharedString::from);
        if self.sel == i {
            crate::announce_choice("emoji", &name);
        }
        let cell = div()
            .id(("emoji", i))
            .size(px(CELL))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(t.radii.md)
            .border_1()
            .border_color(if marked {
                c.accent
            } else {
                gpui::transparent_black()
            })
            .cursor_pointer()
            .text_size(px(20.))
            .line_height(px(24.))
            .when(marked, |d| d.bg(c.accent_soft))
            .when(self.sel == i, |d| d.bg(c.popover_hover))
            .when(self.sel == i && !marked, |d| {
                d.border_color(c.border_strong)
            })
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.sel != i {
                    this.sel = i;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(i, cx)))
            .child(emoji);
        list_option(cell, name, self.sel == i, Some(marked)).into_any_element()
    }
}

impl Render for EmojiPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let c = t.colors;
        let mut list: Vec<AnyElement> = vec![];
        let mut i = 0;
        for s in self.sections.clone() {
            list.push(
                div()
                    .h(px(24.))
                    .flex_none()
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .text_size(t.text.micro)
                    .font_weight(FontWeight(500.))
                    .text_color(c.text_tertiary)
                    .child(s.title)
                    .into_any_element(),
            );
            for row in s.emoji.chunks(COLUMNS) {
                let cells: Vec<AnyElement> = row
                    .iter()
                    .map(|e| {
                        let cell = self.render_cell(i, e.clone(), cx);
                        i += 1;
                        cell
                    })
                    .collect();
                list.push(div().flex().flex_none().children(cells).into_any_element());
            }
        }
        let empty = self.sections.is_empty();
        let current = self.current();
        let name = current
            .as_ref()
            .and_then(|e| emoji_name(e))
            .unwrap_or_default();
        macro_rules! arrows {
            ($el:expr, $($action:ident => $m:ident),*) => {
                $el$(.capture_action(cx.listener(|this, _: &input::$action, _, cx| {
                    this.go(Move::$m, cx);
                    cx.stop_propagation();
                })))*
            };
        }
        arrows!(
            div(),
            Left => Left, Right => Right, Up => Up, Down => Down, Home => First, End => Last
        )
        .w_full()
        .flex()
        .flex_col()
        // A click on a cell must not take focus from the search field (that would dismiss).
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .child(
            div()
                .h(px(36.))
                .flex_none()
                .px(px(8.))
                .flex()
                .items_center()
                .overflow_hidden()
                .border_b_1()
                .border_color(c.border_subtle)
                .text_size(t.text.body)
                .child(div().w_full().child(self.input.clone())),
        )
        .child(
            list_box(
                div()
                    .id("emoji-list")
                    .h(px(LIST_H))
                    .px(px(PAD))
                    .py(px(4.))
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .when(empty, |d| {
                        d.items_center()
                            .justify_center()
                            .text_size(t.text.small)
                            .text_color(c.text_tertiary)
                            .child(i18n::t(i18n::MAC_UI_NO_EMOJI))
                    })
                    .children(list),
                i18n::t(i18n::MAC_UI_EMOJI),
            )
            .with_scrollbar_for(&self.scroll),
        )
        .child(
            div()
                .h(px(32.))
                .flex_none()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .border_t_1()
                .border_color(c.border_subtle)
                .text_size(t.text.small)
                .text_color(c.text_secondary)
                .children(current.map(|e| div().text_size(px(16.)).child(e)))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(name),
                ),
        )
    }
}
