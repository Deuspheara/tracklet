//! The scrollbar of a scroll area: hidden at rest, it shows while the content moves or the
//! pointer is on it, and its thumb can be dragged. It takes no room in the layout.
//! Props: the scrolling element (or a list and its handle), the handle when the caller keeps one.
//! States: hidden, visible (scrolling), hovered / dragged (stronger thumb); fades with the motion
//! tokens, instantly with reduced motion. Colours: the theme (`foundation::set_theme`).
//! Entry points: `ScrollbarExt::{with_scrollbar, with_scrollbar_for}`.
//! Behaviour from `gpui-base`'s `Scrollbar`.
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, ScrollHandle, StatefulInteractiveElement, Window,
};
use gpui_base::{Scrollbar, ScrollbarHandle};

/// Give a scroll area its scrollbar. Call it last, on the element that has `overflow_*_scroll`.
pub trait ScrollbarExt: StatefulInteractiveElement + Element + Sized {
    /// For a scroll area nobody else holds a handle of.
    fn with_scrollbar(self) -> Scrolling<Self> {
        Scrolling { area: self }
    }

    /// For a scroll area that already tracks `handle`.
    fn with_scrollbar_for(self, handle: &ScrollHandle) -> Overlaid {
        let id = Element::id(&self).expect("a scroll area has an id");
        scrollbar_over((id, "scrollbar"), self.track_scroll(handle), handle)
    }
}

impl<E: StatefulInteractiveElement + Element> ScrollbarExt for E {}

/// `content` (a scrolling element or list that moves with `handle`) under the scrollbar `id`.
pub fn scrollbar_over<H: ScrollbarHandle + Clone>(
    id: impl Into<ElementId>,
    content: impl IntoElement,
    handle: &H,
) -> Overlaid {
    Overlaid {
        content: content.into_any_element(),
        bar: Some(Scrollbar::vertical(handle).id(id)),
    }
}

/// See [`ScrollbarExt::with_scrollbar`]: keeps the area's handle between frames.
#[derive(IntoElement)]
pub struct Scrolling<E: StatefulInteractiveElement + Element> {
    area: E,
}

impl<E: StatefulInteractiveElement + Element> RenderOnce for Scrolling<E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = Element::id(&self.area).expect("a scroll area has an id");
        let handle = window
            .use_keyed_state((id, "scroll-handle"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        self.area.with_scrollbar_for(&handle)
    }
}

/// A scroll area and its bar, laid out as the area alone.
pub struct Overlaid {
    content: AnyElement,
    bar: Option<Scrollbar>,
}

impl Element for Overlaid {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.content.prepaint(window, cx);
        // After the area, so the handle knows this frame's size.
        let mut bar = self.bar.take()?.into_any_element();
        bar.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
        Some(bar)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        bar: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
        if let Some(bar) = bar {
            bar.paint(window, cx);
        }
    }
}

/// The panel under its scrollbar, tracked by the caller's handle when there is one.
pub(crate) fn scrolling<E: StatefulInteractiveElement + Element>(
    panel: E,
    handle: Option<&ScrollHandle>,
) -> AnyElement {
    match handle {
        Some(h) => panel.with_scrollbar_for(h).into_any_element(),
        None => panel.with_scrollbar().into_any_element(),
    }
}
