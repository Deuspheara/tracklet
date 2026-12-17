//! The one popover primitive: a panel anchored to a trigger (or a point) that floats above the page,
//! flips and fits inside the window, and never takes layout space.
//! Props: target (`Bounds` of the trigger or a `Point`), `side` (below / above / right / left),
//! `align` (start / center / end), `gap`, `min_width_of_trigger`, `max_height`, `margin` (window
//! edge, 8 px), `priority`, `on_dismiss` (click outside + Esc), `backdrop`, `exit`,
//! `track_scroll` (so a keyboard cursor can be scrolled into view), `semantics` (what assistive
//! technology calls the panel).
//! States: entering (fade + 4 px slide toward its place), settled, exiting (`exit` set: fades out
//! and shields input); instant with reduced motion.
//! Entry points: `anchored_popover`, `popover_bounds_of`, `place_popover` (pure, unit-tested),
//! with `trigger_bounds` / `trigger_bounds_of` (anchors.rs) as the usual target source.
//! Depends on: gpui `deferred` + `anchored` (so the panel paints above everything and is
//! positioned in window space, whatever its parent or scroll offset), `motion`.
//! Behaviour: below-start by default; when the panel does not fit on its side it flips to the
//! other side (submenus: right flips to left), then snaps inside the window with an 8 px margin;
//! its height is capped to the room left (the panel scrolls inside; a panel on a `Point` may use
//! the whole window height); a transparent backdrop
//! swallows the outside click that dismisses it (left or right button); Esc dismisses it from
//! anywhere (window-level key listener). The panel's final bounds are recorded every frame for
//! tests (`popover_bounds_of`).
//! Not allowed: callers positioning popovers with `.absolute()` and guessed offsets.
use crate::motion::{self, Dir};
use gpui::prelude::*;
use gpui::{
    Anchor, AnyElement, App, Bounds, DispatchPhase, Div, ElementId, Global, KeyDownEvent,
    MouseButton, Pixels, Point, Role, ScrollHandle, SharedString, StatefulInteractiveElement,
    Window, anchored, canvas, deferred, div, point, px, size,
};
use gpui_base::TestSupportExt as _;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// Distance kept to every window edge.
pub const WINDOW_MARGIN: f32 = 8.;
/// Gap between trigger and panel.
pub const POPOVER_GAP: f32 = 4.;
/// Lowest height the panel is squeezed to before it scrolls.
const MIN_FIT_H: f32 = 120.;

/// Side of the target the panel prefers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Below,
    Above,
    Right,
    Left,
}

/// Alignment along the target's edge (start = left edge for below/above, top edge for right/left).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Start,
    Center,
    End,
}

/// What the panel is attached to.
#[derive(Clone, Copy)]
pub enum Target {
    Bounds(Bounds<Pixels>),
    Point(Point<Pixels>),
}

impl Target {
    /// The target as bounds (a point is a zero-size box).
    pub fn bounds(self) -> Bounds<Pixels> {
        match self {
            Target::Bounds(b) => b,
            Target::Point(p) => Bounds {
                origin: p,
                size: size(px(0.), px(0.)),
            },
        }
    }
}
impl From<Bounds<Pixels>> for Target {
    fn from(b: Bounds<Pixels>) -> Self {
        Target::Bounds(b)
    }
}
impl From<Point<Pixels>> for Target {
    fn from(p: Point<Pixels>) -> Self {
        Target::Point(p)
    }
}

/// Final panel bounds of the open popovers, by id (read by tests and the capture harness).
#[derive(Default)]
pub struct PopoverBounds(HashMap<SharedString, Bounds<Pixels>>);
impl Global for PopoverBounds {}

/// Window-space bounds the popover `id` painted at during the last frame.
pub fn popover_bounds_of(cx: &App, id: &str) -> Option<Bounds<Pixels>> {
    cx.try_global::<PopoverBounds>()
        .and_then(|b| b.0.get(id).copied())
}

/// Forget the recorded bounds of every popover (tests: "nothing is open").
pub fn clear_popover_bounds(cx: &mut App) {
    cx.default_global::<PopoverBounds>().0.clear();
}

/// Pure placement: where the panel of `panel` size ends up for `target` in a `win`dow, following
/// the same rules gpui's `anchored` applies (flip when it overflows and the other side overflows
/// less, then snap inside the margin). Used by the unit tests as the specification.
pub fn place_popover(
    target: Bounds<Pixels>,
    panel: gpui::Size<Pixels>,
    win: gpui::Size<Pixels>,
    side: Side,
    align: Align,
    gap: Pixels,
    margin: Pixels,
) -> Bounds<Pixels> {
    let overflow = |b: Bounds<Pixels>| -> f32 {
        let (l, t, r, bo) = (
            f32::from(margin),
            f32::from(margin),
            f32::from(win.width) - f32::from(margin),
            f32::from(win.height) - f32::from(margin),
        );
        (l - f32::from(b.left())).max(0.)
            + (f32::from(b.right()) - r).max(0.)
            + (t - f32::from(b.top())).max(0.)
            + (f32::from(b.bottom()) - bo).max(0.)
    };
    let at = |side: Side| -> Bounds<Pixels> {
        let (tl, tr, tt, tb) = (target.left(), target.right(), target.top(), target.bottom());
        let (cx, cy) = (target.center().x, target.center().y);
        let (w, h) = (panel.width, panel.height);
        let (x, y) = match side {
            Side::Below | Side::Above => {
                let x = match align {
                    Align::Start => tl,
                    Align::End => tr - w,
                    Align::Center => cx - w / 2.,
                };
                let y = if side == Side::Below {
                    tb + gap
                } else {
                    tt - gap - h
                };
                (x, y)
            }
            Side::Right | Side::Left => {
                let y = match align {
                    Align::Start => tt,
                    Align::End => tb - h,
                    Align::Center => cy - h / 2.,
                };
                let x = if side == Side::Right {
                    tr + gap
                } else {
                    tl - gap - w
                };
                (x, y)
            }
        };
        Bounds {
            origin: point(x, y),
            size: panel,
        }
    };
    let opposite = match side {
        Side::Below => Side::Above,
        Side::Above => Side::Below,
        Side::Right => Side::Left,
        Side::Left => Side::Right,
    };
    let mut b = at(side);
    let flipped = at(opposite);
    if overflow(flipped) < overflow(b) {
        b = flipped;
    }
    let m = f32::from(margin);
    let (ww, wh) = (f32::from(win.width), f32::from(win.height));
    let mut x = f32::from(b.origin.x);
    let mut y = f32::from(b.origin.y);
    let (w, h) = (f32::from(panel.width), f32::from(panel.height));
    if x + w > ww - m {
        x = ww - m - w;
    }
    if x < m {
        x = m;
    }
    if y + h > wh - m {
        y = wh - m - h;
    }
    if y < m {
        y = m;
    }
    Bounds {
        origin: point(px(x), px(y)),
        size: panel,
    }
}

type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

/// A popover panel (`content`, usually `popover_shell(..)`) anchored to `target`; return it from
/// render anywhere (it is absolute, zero-size and deferred, so it never shifts the layout).
pub fn anchored_popover(
    id: impl Into<ElementId>,
    target: impl Into<Target>,
    content: Div,
) -> AnchoredPopover {
    AnchoredPopover {
        id: id.into(),
        target: target.into(),
        content,
        side: Side::Below,
        align: Align::Start,
        gap: px(POPOVER_GAP),
        min_w_trigger: false,
        max_h: None,
        margin: px(WINDOW_MARGIN),
        priority: 20,
        dismiss: None,
        esc: true,
        backdrop: true,
        exit: super::focus::ghost_exit(),
        scroll: None,
        semantics: None,
    }
}

/// See the module docs.
#[derive(IntoElement)]
pub struct AnchoredPopover {
    id: ElementId,
    target: Target,
    content: Div,
    side: Side,
    align: Align,
    gap: Pixels,
    min_w_trigger: bool,
    max_h: Option<Pixels>,
    margin: Pixels,
    priority: usize,
    dismiss: Option<Dismiss>,
    esc: bool,
    backdrop: bool,
    exit: Option<Duration>,
    scroll: Option<ScrollHandle>,
    semantics: Option<(Role, SharedString)>,
}

impl AnchoredPopover {
    /// Preferred side (default below).
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    /// Alignment along the trigger edge (default start).
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    /// Gap to the trigger (default 4 px).
    pub fn gap(mut self, g: Pixels) -> Self {
        self.gap = g;
        self
    }
    /// The panel is at least as wide as the trigger (selects, dropdown buttons).
    pub fn min_width_of_trigger(mut self) -> Self {
        self.min_w_trigger = true;
        self
    }
    /// Cap the panel height; it scrolls inside (also capped to the room in the window).
    pub fn max_height(mut self, h: Pixels) -> Self {
        self.max_h = Some(h);
        self
    }
    /// Paint order among deferred layers (default 20).
    pub fn priority(mut self, p: usize) -> Self {
        self.priority = p;
        self
    }
    /// Called on click outside (either button) and on Esc.
    pub fn on_dismiss(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.dismiss = Some(Rc::new(f));
        self
    }
    /// Callers that run their own Esc logic (multi-level menus, pickers with an input) opt out.
    pub fn esc_dismisses(mut self, on: bool) -> Self {
        self.esc = on;
        self
    }
    /// `false` for a submenu: the root panel's backdrop already catches outside clicks.
    pub fn backdrop(mut self, on: bool) -> Self {
        self.backdrop = on;
        self
    }
    /// Track the panel's scrolling with `handle` (`scroll_to_item` indexes the content's
    /// direct children).
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }
    /// Read by assistive technology as a `role` called `name` (not while it is closing).
    pub fn semantics(mut self, role: Role, name: impl Into<SharedString>) -> Self {
        self.semantics = Some((role, name.into()));
        self
    }
    /// Closing: fade the panel out over `dur` and shield input (presence ghost render).
    pub fn exit(mut self, dur: Option<Duration>) -> Self {
        self.exit = dur.or(self.exit);
        self
    }
}

impl RenderOnce for AnchoredPopover {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let win = window.viewport_size();
        let m = self.margin;
        let tb = self.target.bounds();
        let (ww, wh) = (f32::from(win.width), f32::from(win.height));
        let mm = f32::from(m);
        let gap = f32::from(self.gap);
        // Room for the panel: the larger of the two vertical sides, or the whole column beside it.
        // A panel opened at a point (context menu) has no trigger to keep clear: it may use the
        // whole window height, and is snapped inside it.
        let room = match self.side {
            _ if matches!(self.target, Target::Point(_)) => wh - 2. * mm,
            Side::Below | Side::Above => {
                let below = wh - f32::from(tb.bottom()) - gap - mm;
                let above = f32::from(tb.top()) - gap - mm;
                below.max(above)
            }
            Side::Right | Side::Left => wh - 2. * mm,
        }
        .max(MIN_FIT_H);
        let cap = self.max_h.map_or(room, |h| f32::from(h).min(room));
        let (corner, anchor, offset, dir) = geometry(self.side, self.align, self.gap);
        let id = self.id.clone();
        let exiting = self.exit.is_some();

        let panel = self
            .content
            .id(id.clone())
            .max_h(px(cap))
            .max_w(px((ww - 2. * mm).max(120.)))
            .when(
                self.min_w_trigger && matches!(self.side, Side::Below | Side::Above),
                |d| d.min_w(tb.size.width),
            )
            .overflow_y_scroll()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| {
                crate::claim_right_click();
                cx.stop_propagation()
            });
        let scroll = self.scroll.as_ref();
        let panel = match self.semantics.filter(|_| !exiting) {
            Some((role, name)) => super::scrollbar::scrolling(
                panel.role(role).aria_label(name).test_support(),
                scroll,
            ),
            None => super::scrollbar::scrolling(panel, scroll),
        };

        let key: SharedString = match &id {
            ElementId::Name(n) => n.clone(),
            other => format!("{other:?}").into(),
        };
        let esc = self.esc.then(|| self.dismiss.clone()).flatten();
        let probe = canvas(
            {
                let key = key.clone();
                move |b, _w, cx| {
                    // One that is fading out is already closed.
                    if !exiting {
                        cx.default_global::<PopoverBounds>().0.insert(key, b);
                    }
                }
            },
            move |_, _, window, _cx| {
                if let Some(d) = esc {
                    window.on_key_event(move |ev: &KeyDownEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && ev.keystroke.key == "escape" {
                            d(window, cx);
                            cx.stop_propagation();
                        }
                    });
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let holder = div()
            .relative()
            .child(panel)
            .child(probe)
            // Closed: no row under the fade takes a click.
            .when(exiting, |h| h.child(div().absolute().inset_0().occlude()));
        let holder: AnyElement = match self.exit {
            Some(dur) => motion::fade_out(holder, (id.clone(), "exit"), dur),
            None => motion::slide_fade_in(
                holder,
                (id.clone(), "enter"),
                dir,
                motion::SLIDE_PX,
                motion::BASE,
            ),
        };

        let placed = deferred(
            anchored()
                .attach(tb, corner)
                .anchor(anchor)
                .offset(offset)
                .snap_to_window_with_margin(m)
                .child(holder),
        )
        .with_priority(self.priority);

        let mut root = div().absolute().top_0().left_0().size(px(0.));
        // None while fading out: the next click belongs to the page.
        if self.backdrop && !exiting {
            let dismiss = self.dismiss.clone();
            let mut shield = div()
                .id((id.clone(), "backdrop"))
                .w(win.width)
                .h(win.height)
                .occlude();
            if let Some(d) = dismiss {
                let d2 = d.clone();
                shield = shield
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| d(window, cx))
                    .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                        crate::claim_right_click();
                        d2(window, cx)
                    });
            }
            root = root.child(
                deferred(
                    anchored()
                        .position(point(px(0.), px(0.)))
                        .anchor(Anchor::TopLeft)
                        .child(shield),
                )
                .with_priority(self.priority),
            );
        }
        root.child(placed)
    }
}

/// (corner of the target, anchor of the panel, offset, enter direction) for `side` / `align`.
fn geometry(side: Side, align: Align, gap: Pixels) -> (Anchor, Anchor, Point<Pixels>, Dir) {
    use Anchor::*;
    match side {
        Side::Below => {
            let (c, a) = match align {
                Align::Start => (BottomLeft, TopLeft),
                Align::Center => (BottomCenter, TopCenter),
                Align::End => (BottomRight, TopRight),
            };
            (c, a, point(px(0.), gap), Dir::Down)
        }
        Side::Above => {
            let (c, a) = match align {
                Align::Start => (TopLeft, BottomLeft),
                Align::Center => (TopCenter, BottomCenter),
                Align::End => (TopRight, BottomRight),
            };
            (c, a, point(px(0.), -gap), Dir::Up)
        }
        Side::Right => {
            let (c, a) = match align {
                Align::Start => (TopRight, TopLeft),
                Align::Center => (RightCenter, LeftCenter),
                Align::End => (BottomRight, BottomLeft),
            };
            (c, a, point(gap, px(0.)), Dir::Right)
        }
        Side::Left => {
            let (c, a) = match align {
                Align::Start => (TopLeft, TopRight),
                Align::Center => (LeftCenter, RightCenter),
                Align::End => (BottomLeft, BottomRight),
            };
            (c, a, point(-gap, px(0.)), Dir::Left)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(w), px(h)),
        }
    }
    fn win(w: f32, h: f32) -> gpui::Size<Pixels> {
        size(px(w), px(h))
    }
    fn place(
        t: Bounds<Pixels>,
        p: (f32, f32),
        w: (f32, f32),
        side: Side,
        a: Align,
    ) -> Bounds<Pixels> {
        place_popover(
            t,
            size(px(p.0), px(p.1)),
            win(w.0, w.1),
            side,
            a,
            px(4.),
            px(8.),
        )
    }
    fn inside(b: Bounds<Pixels>, w: (f32, f32)) -> bool {
        f32::from(b.left()) >= 8.
            && f32::from(b.top()) >= 8.
            && f32::from(b.right()) <= w.0 - 8.
            && f32::from(b.bottom()) <= w.1 - 8.
    }

    #[test]
    fn below_start_by_default() {
        let b = place(
            r(100., 100., 80., 28.),
            (200., 100.),
            (800., 600.),
            Side::Below,
            Align::Start,
        );
        assert_eq!((f32::from(b.left()), f32::from(b.top())), (100., 132.));
    }

    #[test]
    fn flips_above_when_no_room_below() {
        let t = r(100., 500., 80., 28.);
        let b = place(t, (200., 150.), (800., 600.), Side::Below, Align::Start);
        assert_eq!(f32::from(b.bottom()), 496.);
        assert!(!b.intersects(&t));
    }

    #[test]
    fn snaps_inside_at_the_right_edge() {
        let t = r(760., 100., 30., 28.);
        let b = place(t, (240., 100.), (800., 600.), Side::Below, Align::Start);
        assert!(inside(b, (800., 600.)));
    }

    #[test]
    fn submenu_flips_left_when_no_room_right() {
        let t = r(560., 100., 240., 32.);
        let b = place(t, (240., 200.), (800., 600.), Side::Right, Align::Start);
        assert!(f32::from(b.right()) <= f32::from(t.left()));
    }

    #[test]
    fn end_alignment_right_edges_meet() {
        let b = place(
            r(300., 100., 100., 28.),
            (200., 80.),
            (800., 600.),
            Side::Below,
            Align::End,
        );
        assert_eq!(f32::from(b.right()), 400.);
    }

    #[test]
    fn always_inside_for_a_grid_of_triggers() {
        for wnd in [(1440., 900.), (1000., 640.), (800., 560.)] {
            for fx in [0.0f32, 0.5, 1.0] {
                for fy in [0.0f32, 0.5, 1.0] {
                    let t = r((wnd.0 - 60.) * fx, (wnd.1 - 28.) * fy, 60., 28.);
                    for side in [Side::Below, Side::Above, Side::Right, Side::Left] {
                        let b = place(t, (240., 300.), wnd, side, Align::Start);
                        assert!(inside(b, wnd), "{wnd:?} {fx} {fy} {side:?} {b:?}");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "anchored_popover_ghost_tests.rs"]
mod ghost_tests;
