//! Layout and painting of `TextInput`: point / offset geometry, the GPUI `Element` that shapes and
//! paints the text, and `Render` which wires key actions to handlers.
use super::*;

impl TextInput {
    pub(in crate::input) fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        let lines = self.lines.borrow();
        let lb = lines
            .iter()
            .find(|lb| index >= lb.start && index <= lb.end())?;
        lb.position(index - lb.start)
    }
    pub(in crate::input) fn lines_lh_at(&self, index: usize) -> Pixels {
        self.lines
            .borrow()
            .iter()
            .find(|l| index >= l.start && index <= l.end())
            .map(|l| l.lh)
            .unwrap_or(self.line_height)
    }
    pub(in crate::input) fn index_for_local_point(&self, p: Point<Pixels>) -> usize {
        let lines = self.lines.borrow();
        let mut shown = lines.iter().filter(|l| !l.hidden).peekable();
        while let Some(lb) = shown.next() {
            if p.y < lb.bottom() || shown.peek().is_none() {
                return lb.start + lb.index_at(p);
            }
        }
        0
    }
    /// The point to aim for when the caret at `from` moves a row up or down, `aim` being one
    /// row away: past the padding, pictures and drawings around its line.
    pub(in crate::input) fn vertical_target(&self, from: usize, dir: i32, aim: Pixels) -> Pixels {
        let lines = self.lines.borrow();
        let Some(n) = lines
            .iter()
            .position(|l| from >= l.start && from <= l.end())
        else {
            return aim;
        };
        let here = &lines[n];
        if dir < 0 && aim < here.y {
            return here.top() - px(1.);
        }
        if dir > 0 && aim >= here.y + here.height() {
            let next = lines[n + 1..].iter().find(|l| !l.hidden);
            return next.map_or(aim, |l| l.y + px(1.));
        }
        aim
    }
    /// A click on a to-do checkbox: (line start byte, block).
    pub(in crate::input) fn checkbox_hit(&self, local: Point<Pixels>) -> Option<(usize, Block)> {
        let lines = self.lines.borrow();
        lines.iter().find_map(|lb| {
            (matches!(lb.block, Block::Todo | Block::Done)
                && local.x >= Pixels::ZERO
                && local.x < lb.indent
                && local.y >= lb.y
                && local.y < lb.y + lb.lh)
                .then_some((lb.start, lb.block))
        })
    }
    pub(in crate::input) fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let Some(bounds) = self.last_bounds else {
            return 0;
        };
        if self.content.is_empty() {
            return 0;
        }
        self.index_for_local_point(point(position.x - bounds.left(), position.y - bounds.top()))
    }
}

struct TextElement {
    input: Entity<TextInput>,
}
struct Prepaint {
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl gpui::Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _ii: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let input = self.input.clone();
        if input.read(cx).rich {
            input.update(cx, |i, _| i.reveal_caret());
        }
        let (multiline, lh) = (
            input.read(cx).multiline || input.read(cx).wrap,
            window.line_height(),
        );
        if !multiline {
            style.size.height = lh.into();
            return (window.request_layout(style, [], cx), ());
        }
        // Measured layout: shape at the available width so the height follows the wrapped text.
        let lines = input.read(cx).lines.clone();
        let this = input.clone();
        // Measure closures run after the tree is built, outside the parents' text styles: carry the
        // style in effect here (title sizes differ from the body size) into the measurement.
        // Only wrapping single-line inputs (titles) need it; multi-line bodies keep the tuned metrics.
        let carry = input.read(cx).wrap;
        let ts = window.text_style();
        let refine = gpui::TextStyleRefinement {
            font_family: Some(ts.font_family.clone()),
            font_size: Some(ts.font_size),
            line_height: Some(ts.line_height),
            font_weight: Some(ts.font_weight),
            ..Default::default()
        };
        let id = window.request_measured_layout(style, move |known, avail, window, cx| {
            let width = known.width.or(match avail.width {
                gpui::AvailableSpace::Definite(w) => Some(w),
                _ => None,
            });
            window.with_text_style(carry.then(|| refine.clone()), |window| {
                let lh = window.line_height();
                let shaped = rich::shape_lines(&this, width, window, cx);
                let h: Pixels = shaped
                    .last()
                    .map(|l| l.y + l.height())
                    .unwrap_or(Pixels::ZERO);
                *lines.borrow_mut() = shaped;
                size(width.unwrap_or(px(400.)), h.max(lh))
            })
        });
        (id, ())
    }
    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _ii: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _rl: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let lh = window.line_height();
        let t = theme(cx);
        let shaped = rich::shape_lines(&self.input, Some(bounds.size.width), window, cx);
        self.input.update(cx, |i, _| {
            *i.lines.borrow_mut() = shaped;
            i.line_height = lh;
            i.last_bounds = Some(bounds);
        });
        TextInput::track_caret(&self.input, bounds, window, cx);
        let input = self.input.read(cx);
        let sel = input.selected_range.clone();
        let mut selection = vec![];
        let mut cursor = None;
        if sel.is_empty() && !input.blink.dark {
            if let Some(p) = input.position_for_index(input.cursor_offset()) {
                let clh = input.lines_lh_at(input.cursor_offset());
                cursor = Some(fill(
                    Bounds::new(
                        point(bounds.left() + p.x, bounds.top() + p.y),
                        size(px(1.5), clh),
                    ),
                    t.colors.accent,
                ));
            }
        } else {
            for r in input.selection_rects(&sel, bounds.size.width) {
                selection.push(fill(
                    Bounds::from_corners(
                        point(bounds.left() + r.left(), bounds.top() + r.top()),
                        point(bounds.left() + r.right(), bounds.top() + r.bottom()),
                    ),
                    t.colors.accent_soft,
                ));
            }
        }
        Prepaint { selection, cursor }
    }
    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _ii: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _rl: &mut (),
        pre: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        for q in pre.selection.drain(..) {
            window.paint_quad(q);
        }
        let t = theme(cx);
        let lines = self.input.read(cx).lines.clone();
        if self.input.read(cx).rich {
            let e = self.input.clone();
            e.update(cx, |i, cx| i.paint_decorations(bounds, &t, window, cx));
        }
        for lb in lines.borrow().iter() {
            lb.paint_text(bounds, window, cx);
        }
        let e = self.input.clone();
        e.update(cx, |i, cx| i.paint_remote_cursors(bounds, &t, window, cx));
        if focus.is_focused(window)
            && let Some(c) = pre.cursor.take()
        {
            window.paint_quad(c);
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A menu belongs to the focused editor: losing focus (Tab, a shortcut) drops it.
        if self.menu.is_some() && !self.focus_handle.is_focused(window) {
            self.menu = None;
        }
        let menu = self.menu_element(cx);
        self.blink(self.focus_handle.is_focused(window), cx);
        let in_table = self.rich && self.block_at(self.cursor_offset()) == Block::Table;
        let ctx = if in_table {
            "TextInput RichText TableCell"
        } else if self.rich {
            "TextInput RichText"
        } else {
            "TextInput"
        };
        let root = div().relative().key_context(ctx);
        self.accessible(root, cx)
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::doc_start))
            .on_action(cx.listener(Self::doc_end))
            .on_action(cx.listener(Self::select_doc_start))
            .on_action(cx.listener(Self::select_doc_end))
            .on_action(cx.listener(Self::delete_word_left))
            .on_action(cx.listener(Self::delete_word_right))
            .on_action(cx.listener(Self::delete_to_line_start))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::submit_now))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::show_character_palette))
            .on_action(cx.listener(Self::toggle_bold))
            .on_action(cx.listener(Self::toggle_italic))
            .on_action(cx.listener(Self::toggle_code))
            .on_action(cx.listener(Self::toggle_strike))
            .on_action(cx.listener(Self::toggle_link_action))
            .on_action(cx.listener(Self::block_numbered))
            .on_action(cx.listener(Self::block_bullet))
            .on_action(cx.listener(Self::block_todo))
            .on_action(cx.listener(Self::table_next))
            .on_action(cx.listener(Self::table_previous))
            .on_action(cx.listener(Self::undo_action))
            .on_action(cx.listener(Self::redo_action))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .when(self.rich, |d| {
                // attachments hook: files dropped on the editor go to the app
                d.on_drop(cx.listener(|_, paths: &gpui::ExternalPaths, _w, cx| {
                    cx.emit(RichEvent::DropFiles(paths.paths().to_vec()));
                }))
            })
            .w_full()
            .child(TextElement { input: cx.entity() })
            .children(menu)
    }
}
