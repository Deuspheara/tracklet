//! Text that cannot be edited but can be selected and copied: comments, descriptions and updates
//! shown for reading. One selection per window runs across every block, in `order`.
//! Props: id, order (place in reading order among all blocks of the window, which is also the
//! order of a copy), text, styled runs; it takes the surrounding text style.
//! States: rest, selected (the fields' selection fill); drag, double click (word), triple click
//! (line) and Shift-click select, a click elsewhere clears, Cmd-C copies one line per block.
//! Entry points: `read_text`, `read_order`, `selection_layer` (once, above the window's
//! content), `copy_selection`.
//!
//! The element is adapted from `gpui-base` 0.11.0, `src/selectable_text.rs`, to keep our own text
//! runs (fonts per run); Apache-2.0, longbridge/gpui-kit; licence in
//! `packaging/licenses/gpui-base-LICENSE-APACHE.txt`.
use crate::theme::theme;
use gpui::{
    App, Bounds, ClipboardItem, CursorStyle, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, Pixels, Point, SharedString,
    StyledText, Subscription, TextRun, Window, fill, point,
};
use gpui_base::{TextSelection, TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};

/// The window's selection: render it once, before the content it covers.
pub fn selection_layer() -> impl IntoElement {
    gpui_base::TextSelectionLayer
}

/// Copy the selected read-only text to the clipboard; `false` when nothing is selected.
pub fn copy_selection(window: &mut Window, cx: &mut App) -> bool {
    let text = TextSelection::selected_text(window, cx);
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
    true
}

/// The `order` of text written at `ms` (descriptions, which come first, use 0), leaving room
/// for its lines.
pub fn read_order(ms: i64) -> u64 {
    (ms.max(0) as u64) << 12
}

/// A selectable block of read-only text.
pub fn read_text(id: impl Into<ElementId>, order: u64, text: impl Into<SharedString>) -> ReadText {
    let text: SharedString = text.into();
    ReadText {
        id: id.into(),
        order,
        styled: StyledText::new(text.clone()),
        text,
    }
}

/// See the module docs.
pub struct ReadText {
    id: ElementId,
    order: u64,
    text: SharedString,
    styled: StyledText,
}

impl ReadText {
    /// Fonts and colours per run, which must cover the text.
    pub fn runs(mut self, runs: Vec<TextRun>) -> Self {
        self.styled = self.styled.with_runs(runs);
        self
    }
}

/// What a block keeps between frames.
struct Kept {
    handle: TextSelectionHandle,
    // A drag changes the selection without a frame of its own.
    _refresh: Subscription,
}

/// The rectangles of a selection from `start` to `end` (tops of the two carets).
fn rects(
    start: Point<Pixels>,
    end: Point<Pixels>,
    bounds: Bounds<Pixels>,
    line: Pixels,
) -> Vec<Bounds<Pixels>> {
    let span = |a: Point<Pixels>, b: Point<Pixels>| Bounds::from_corners(a, b);
    if start.y == end.y {
        return vec![span(start, point(end.x, end.y + line))];
    }
    let mut out = vec![span(start, point(bounds.right(), start.y + line))];
    if end.y > start.y + line {
        out.push(span(
            point(bounds.left(), start.y + line),
            point(bounds.right(), end.y),
        ));
    }
    out.push(span(
        point(bounds.left(), end.y),
        point(end.x, end.y + line),
    ));
    out
}

impl Element for ReadText {
    type RequestLayoutState = TextSelectionHandle;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let handle = window.with_element_state(
            id.expect("read_text has an id"),
            |kept: Option<Kept>, window| {
                let kept = kept.unwrap_or_else(|| {
                    let handle = TextSelectionHandle::new(self.text.clone(), cx);
                    let refresh = handle.refresh_window_on_change(window, cx);
                    Kept {
                        handle,
                        _refresh: refresh,
                    }
                });
                (kept.handle.clone(), kept)
            },
        );
        let (layout, ()) = self.styled.request_layout(id, inspector, window, cx);
        (layout, handle)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        handle: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.styled
            .prepaint(id, inspector, bounds, &mut (), window, cx);
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let registration = TextSelectionRegistration::new(hitbox.clone(), bounds)
            .with_document_order(self.order)
            .with_text_bounds(vec![bounds])
            .with_rendered_element(handle, window, cx);
        handle.register(registration, window, cx);
        if super::anchors::probes_enabled() {
            super::anchors::record_probe(cx, format!("read:{}", self.text), bounds);
        }
        hitbox
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        handle: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled.layout().clone();
        let run = TextSelectionRun::new(self.text.clone(), layout.clone(), bounds)
            .with_document_order(self.order);
        let selected = handle.update_runs(&[run], cx);
        let color = theme(cx).colors.accent_soft;
        for range in selected.ranges().iter().flatten() {
            let (Some(start), Some(end)) = (
                layout.position_for_index(range.start),
                layout.position_for_index(range.end),
            ) else {
                continue;
            };
            for r in rects(start, end, layout.bounds(), layout.line_height()) {
                window.paint_quad(fill(r, color));
            }
        }
        window.set_cursor_style(CursorStyle::IBeam, hitbox);
        self.styled
            .paint(id, inspector, bounds, &mut (), &mut (), window, cx);
    }
}
