//! Tooltips: label plus optional `kbd` shortcut chip, delayed first show, instant swap between
//! neighbours, truncation tooltips, and a label over a small table of values.
//! Props: label, optional shortcut, optional rows (read each time the tip is drawn, so data that
//! arrives while it is open appears), show delay from `ui::motion::tooltip_delay`.
//! States: hidden, delayed (450 ms), shown (fades in at `fast`), swapping (another tooltip was
//! visible or hid within 300 ms: shown at once, no fade). gpui hides it on press, scroll, key
//! press and leave. Suppressed in keyboard modality by gpui hover rules.
//! Entry points: `tip` and `table_tip` (builders for `.tooltip(..)`),
//! `TooltipExt::tooltip_with_shortcut`, `truncate_with_tooltip`.
use super::kbd::kbd;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyView, App, Context, Div, ElementId, Pixels, Render,
    SharedString, Stateful, StatefulInteractiveElement, TextRun, Window, canvas, div, px,
};
use std::cell::Cell;
use std::rc::Rc;

/// The label/value lines of a table tooltip.
type Rows = Rc<dyn Fn(&mut App) -> Vec<(SharedString, SharedString)>>;

struct Tip {
    text: SharedString,
    key: Option<SharedString>,
    rows: Option<Rows>,
    /// Another tooltip was warm when this one appeared: swap without fading.
    swap: bool,
}

impl Render for Tip {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows.clone().map(|f| f(cx)).unwrap_or_default();
        let t = theme(cx);
        let head = div()
            .h(px(24.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(self.text.clone())
            .children(self.key.clone().map(|k| kbd(k, cx)));
        let body = div()
            .px(px(8.))
            .flex()
            .flex_col()
            .rounded(t.radii.sm)
            .bg(t.colors.popover)
            .border_1()
            .border_color(t.colors.border_strong)
            .shadow_md()
            .text_size(t.text.small)
            .text_color(t.colors.text)
            .whitespace_nowrap()
            .child(head)
            .when(!rows.is_empty(), |d| {
                d.pb(px(6.))
                    .children(rows.into_iter().map(|(label, value)| {
                        div()
                            .h(px(18.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.))
                            .child(div().text_color(t.colors.text_secondary).child(label))
                            .child(value)
                    }))
            });
        // A tooltip is a root of its own: in a browser it would get the fallback font.
        #[cfg(target_family = "wasm")]
        let body = body.font_family(crate::FONT_UI);
        if self.swap || motion::reduce_motion() {
            return body.into_any_element();
        }
        body.with_animation(
            "tip-fade",
            Animation::new(motion::FAST).with_easing(motion::ease_enter),
            |el, d| el.opacity(d),
        )
        .into_any_element()
    }
}

/// Create the tip view and register it with the tooltip clock (visible count, cooldown refresh).
fn show_tip(
    text: SharedString,
    key: Option<SharedString>,
    rows: Option<Rows>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let swap = motion::tooltip_warm();
    motion::tooltip_shown();
    let e = cx.new(|_| Tip {
        text,
        key,
        rows,
        swap,
    });
    cx.observe_release(&e, |_, cx| {
        motion::tooltip_hidden();
        // After the cooldown, elements must pick the full delay up again.
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(motion::TOOLTIP_COOLDOWN)
                .await;
            cx.update(|cx| cx.refresh_windows());
        })
        .detach();
    })
    .detach();
    // Elements built with the full delay learn that the group is warm now.
    window.refresh();
    e.into()
}

/// Tooltip builder with an optional keyboard hint: `.tooltip(tip("Set status", Some("S")))`.
/// Prefer `.tooltip_with_shortcut(..)`, which also applies the group delay.
pub fn tip(
    text: impl Into<SharedString>,
    key: Option<&'static str>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |window, cx| {
        let key = key.map(SharedString::from);
        show_tip(text.clone(), key, None, window, cx)
    }
}

/// A label (with its shortcut) over label/value lines: `.tooltip(table_tip("Set status", None,
/// |cx| ..))`.
pub fn table_tip(
    text: impl Into<SharedString>,
    key: Option<&'static str>,
    rows: impl Fn(&mut App) -> Vec<(SharedString, SharedString)> + 'static,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    let rows: Rows = Rc::new(rows);
    move |window, cx| {
        let key = key.map(SharedString::from);
        show_tip(text.clone(), key, Some(rows.clone()), window, cx)
    }
}

/// `.tooltip_with_shortcut("Set status", Some("S"))` on any stateful element: label + keycap,
/// first show after 450 ms, instant while the group is warm.
pub trait TooltipExt: StatefulInteractiveElement + Sized {
    fn tooltip_with_shortcut(
        self,
        label: impl Into<SharedString>,
        shortcut: Option<&'static str>,
    ) -> Self {
        let label: SharedString = label.into();
        // The same words name the control for assistive technology (icon buttons have no other).
        self.aria_label(label.clone())
            .tooltip_show_delay(motion::tooltip_delay())
            .tooltip(tip(label, shortcut))
    }
}
impl<T: StatefulInteractiveElement> TooltipExt for T {}

/// Single-line text that ellipsises at its container width and shows the full text in a tooltip
/// only when it is actually cut. `size` is the text size used for the measurement.
pub fn truncate_with_tooltip(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    size: Pixels,
) -> Stateful<Div> {
    let text: SharedString = text.into();
    let width = Rc::new(Cell::new(f32::MAX));
    let w = width.clone();
    let measured = text.clone();
    div()
        .id(id)
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .relative()
        .child(
            canvas(
                move |b, _, _| w.set(f32::from(b.size.width)),
                |_, _, _, _| {},
            )
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full(),
        )
        .child(text.clone())
        .tooltip_show_delay(motion::tooltip_delay())
        .tooltip(move |window, cx| {
            let run = TextRun {
                len: measured.len(),
                font: window.text_style().font(),
                color: theme(cx).colors.text,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let full = window
                .text_system()
                .shape_line(measured.clone(), size, &[run], None)
                .width;
            if f32::from(full) <= width.get() + 0.5 {
                // Not cut: an empty, invisible tip (gpui needs a view).
                return cx.new(|_| Empty).into();
            }
            show_tip(measured.clone(), None, None, window, cx)
        })
}

struct Empty;
impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
