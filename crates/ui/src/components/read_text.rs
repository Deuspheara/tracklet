//! Text that cannot be edited but can be selected and copied: comments, descriptions and updates
//! shown for reading. One selection per window runs across every block, in `order`.
//! Props: id, order (place in reading order among all blocks of the window, which is also the
//! order of a copy), text, styled runs, links (bytes of the text and where they lead); it takes
//! the surrounding text style.
//! States: rest, selected (the fields' selection fill); drag, double click (word), triple click
//! (line) and Shift-click select, a click elsewhere clears, Cmd-C copies one line per block.
//! A link: a pointer over it, its address in a tooltip, opened by a click that selects nothing;
//! it is a tab stop and is announced as a link.
//! Entry points: `read_text`, `read_order`, `selection_layer` (once, above the window's
//! content), `copy_selection`.
//!
//! The element is adapted from `gpui-base` 0.11.0, `src/selectable_text.rs`, to keep our own text
//! runs (fonts per run); Apache-2.0, longbridge/gpui-kit; licence in
//! `packaging/licenses/gpui-base-LICENSE-APACHE.txt`.
use super::focus::FocusExt as _;
use super::list_semantics::Pressable as _;
use super::tooltip::tip;
use crate::theme::theme;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ClipboardItem, CursorStyle, Element, ElementId, GlobalElementId,
    Hitbox, HitboxBehavior, InspectorElementId, IntoElement, LayoutId, Pixels, Point, Role,
    SharedString, StyledText, Subscription, TextRun, Window, div, fill, point, px,
};
use gpui_base::{TextSelection, TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};
use std::ops::Range;
use std::rc::Rc;

/// What opening a link does with its address.
pub type OpenLink = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A link inside a read text: the bytes that read as it, and where it leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextLink {
    pub range: Range<usize>,
    pub url: SharedString,
}

/// Longest address shown in a tooltip; the start, which names the site, is what is kept.
const SHOWN_URL: usize = 96;

fn shown_url(url: &str) -> String {
    match url.char_indices().nth(SHOWN_URL) {
        Some((cut, _)) => format!("{}\u{2026}", &url[..cut]),
        None => url.to_string(),
    }
}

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
        links: vec![],
        open: None,
    }
}

/// See the module docs.
pub struct ReadText {
    id: ElementId,
    order: u64,
    text: SharedString,
    styled: StyledText,
    links: Vec<TextLink>,
    open: Option<OpenLink>,
}

impl ReadText {
    /// Fonts and colours per run, which must cover the text.
    pub fn runs(mut self, runs: Vec<TextRun>) -> Self {
        self.styled = self.styled.with_runs(runs);
        self
    }

    /// Links among the text, in order; `open` is told the address of the one clicked. How they
    /// look is the runs' business.
    pub fn links(mut self, links: Vec<TextLink>, open: OpenLink) -> Self {
        self.links = links;
        self.open = Some(open);
        self
    }

    /// One clickable area over each line a link covers.
    fn link_areas(
        &self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let Some(open) = self.open.clone() else {
            return vec![];
        };
        let layout = self.styled.layout().clone();
        let mut out = vec![];
        for (i, link) in self.links.iter().enumerate() {
            let (Some(start), Some(end)) = (
                layout.position_for_index(link.range.start),
                layout.position_for_index(link.range.end),
            ) else {
                continue;
            };
            let label = self.text.get(link.range.clone()).unwrap_or_default();
            for (part, rect) in rects(start, end, bounds, layout.line_height())
                .into_iter()
                .filter(|r| r.size.width > px(0.))
                .enumerate()
            {
                let (url, open) = (link.url.clone(), open.clone());
                let probe = super::anchors::probes_enabled().then(|| format!("link:{url}"));
                let area = div()
                    .id(("link", i * 64 + part))
                    .w(rect.size.width)
                    .h(rect.size.height)
                    .cursor_pointer()
                    .tooltip(tip(shown_url(&link.url), None))
                    .when_some(probe.filter(|_| part == 0), |d, name| {
                        d.child(super::anchors::probe(name))
                    })
                    .on_click(move |_, window, cx| {
                        // The end of a drag that selected text is not a click.
                        if TextSelection::selected_text(window, cx).trim().is_empty() {
                            open(&url, window, cx);
                        }
                    });
                // Read and reached once, however many lines it takes.
                let area = if part == 0 {
                    area.role(Role::Link)
                        .aria_label(SharedString::from(label.to_string()))
                        .tab_stop_ring(cx)
                } else {
                    area.silent()
                };
                let mut area = area.into_any_element();
                area.prepaint_as_root(rect.origin, rect.size.into(), window, cx);
                out.push(area);
            }
        }
        out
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
    type PrepaintState = (Hitbox, Vec<AnyElement>);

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
        (hitbox, self.link_areas(bounds, window, cx))
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        handle: &mut Self::RequestLayoutState,
        (hitbox, links): &mut Self::PrepaintState,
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
        for area in links {
            area.paint(window, cx);
        }
    }
}
