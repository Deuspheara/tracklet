//! Shared modal frame (scrim + settling panel) and the option row used by pickers and the palette.
//!
//! Owns: `Tracklet::render_modal`, `dialog_slot`, `Tracklet::render_option_row`, `Tick`.
//! Entry points: `modal` (create/palette/picker), `dialog_slot` (settings and project dialogs),
//! `list_row`.
//! Depends on: `ui` theme and motion tokens.
use super::*;
use crate::i18n;
use gpui::DefiniteLength;

gpui::actions!(modal, [CloseModal]);

/// Space kept between a modal and the window's top and bottom edges.
const MARGIN: f32 = 16.;
/// Where a settings or project dialog starts in a tall window.
const DIALOG_TOP: f32 = 143.;
/// Room around a dialog card inside its scroller, so the card's shadow is not clipped.
const SHADOW_ROOM: f32 = 24.;

/// The place of a dialog card over its scrim (a sibling added before this): centred, 143 px down,
/// moving up and then scrolling when the window is too short for it.
pub(crate) fn dialog_slot(card: impl IntoElement, cx: &App) -> impl IntoElement {
    let mut above = div().h(px(DIALOG_TOP - SHADOW_ROOM)).min_h_0();
    above.style().flex_shrink = Some(1000.);
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .child(above)
        .child(
            div()
                .id("dialog-scroll")
                .min_h_0()
                .p(px(SHADOW_ROOM))
                .overflow_y_scroll()
                .child(
                    div()
                        .relative()
                        .occlude()
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe("dialog-card".into()))
                        })
                        .child(ui::focus_trap(div(), "dialog", cx).child(card)),
                )
                .with_scrollbar(),
        )
}

/// Whether an option row is a choice that is on.
#[derive(Clone, Copy)]
pub(crate) enum Tick {
    /// Not a choice (a command, "create new").
    None,
    /// Ticked at the end of the row when on.
    End(bool),
    /// A check box the caller draws in the lead.
    Lead(bool),
}

impl Tracklet {
    /// Centred modal: scrim fades in (`SLOW`), panel fades and settles 6px down. `top` is a length
    /// (px or a fraction of the window height). In a short window the panel moves up, then shrinks
    /// (a `flex_col` body shrinks its lists) and scrolls, so it never leaves the window.
    pub(crate) fn render_modal(
        &self,
        cx: &mut Context<Self>,
        name: &'static str,
        width: f32,
        top: impl Into<DefiniteLength>,
        body: impl IntoElement,
    ) -> AnyElement {
        let t = theme(cx);
        let top: DefiniteLength = top.into();
        // The space above the panel gives way long before the panel does.
        let mut above = div().h(top).min_h(px(MARGIN));
        above.style().flex_shrink = Some(1000.);
        let panel = ui::focus_trap(div(), "modal", cx)
            .w(px(width))
            // A window narrower than the panel (a phone) shrinks it.
            .max_w(px(self.nav.win_w - 2. * MARGIN))
            .min_h_0()
            .max_h(px(560.))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .rounded(t.radii.xl)
            .bg(t.colors.popover)
            .border_1()
            .border_color(t.colors.border_strong)
            .shadow_lg()
            .overflow_hidden()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("modal-panel".into()))
            })
            .child(
                div()
                    .id("modal-body")
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .child(body)
                    .with_scrollbar(),
            );
        deferred(super::presence::exit_fade(
            div()
                .id("modal-backdrop")
                // Escape closes it even when no field inside has the keyboard.
                .key_context("ModalDialog")
                .on_action(cx.listener(|this, _: &CloseModal, window, cx| {
                    this.request_close_create(window, cx)
                }))
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.request_close_create(window, cx)),
                )
                .child(scrim(
                    if t.mode == ui::Mode::Dark {
                        t.colors.overlay.opacity(1.3)
                    } else {
                        t.colors.overlay
                    },
                    "modal-scrim",
                ))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(above)
                        .child(ui::dialog_semantics(
                            // Shrinks with the panel in a short window.
                            div().min_h_0().flex().flex_col().child(ui::enter(
                                panel,
                                "modal-panel",
                                ui::motion::SLOW,
                                |el, d| el.opacity(d).mt(px(6. * (1. - d))),
                            )),
                            "modal-dialog",
                            name,
                        ))
                        .child(div().h(px(MARGIN)).flex_none()),
                ),
            "modal-exit",
        ))
        .with_priority(10)
        .into_any_element()
    }

    /// A list row shared by pickers and the palette: icon, label, tick, key hint.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_option_row(
        &self,
        i: usize,
        h: f32,
        cursor: bool,
        lead: Option<AnyElement>,
        label: String,
        tick: Tick,
        hint: AnyElement,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let t = theme(cx);
        // What a screen reader says: on or off for check boxes, only "on" for the rest.
        let chosen = match tick {
            Tick::None => None,
            Tick::End(on) => on.then_some(true),
            Tick::Lead(on) => Some(on),
        };
        let name = label.clone();
        // The keyboard stays in the search field, so the highlighted row is spoken.
        if cursor && self.overlay != crate::app::Overlay::None {
            let on = if chosen == Some(true) {
                i18n::t(i18n::MAC_SERVICES_CHECKED_SUFFIX)
            } else {
                ""
            };
            ui::announce_choice("list", &format!("{label}{on}"));
        }
        let row = div()
            .id(("opt", i))
            .h(px(h))
            .flex_none()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(t.radii.md)
            .text_size(t.text.body)
            .font_weight(FontWeight(400.))
            .text_color(t.colors.text)
            .cursor_pointer()
            .bg(if cursor {
                t.colors.popover_hover
            } else {
                gpui::transparent_black()
            })
            .when(ui::probes_enabled(), |d| {
                d.relative().child(ui::probe(format!("opt:{label}")))
            })
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| on_click(this, window, cx)),
            )
            .children(lead.map(|l| {
                div()
                    .w(px(16.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .child(l)
            }))
            .child(ui::truncate_with_tooltip(("opt-label", i), label, t.text.body).flex_1())
            .when(matches!(tick, Tick::End(_)), |d| {
                d.child(
                    div()
                        .w(px(16.))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .when(matches!(tick, Tick::End(true)), |c| {
                            c.child(icon("check", 15., t.colors.text))
                        }),
                )
            })
            .child(hint);
        ui::list_option(row, name, cursor, chosen).into_any_element()
    }
}
