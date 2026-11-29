//! Confirmation shown for an invitation link before anything is accepted (links are untrusted).
//!
//! Owns: `Tracklet::render_invite_prompt`. Entry points: `overlays_layer`.
//! Depends on: `app/actions/open.rs` (`confirm_invite`, `dismiss_invite`).
//! Keys: Cancel has the focus (Enter / Space dismiss), Tab reaches Accept, Esc dismisses.
use super::*;
use gpui::{KeyDownEvent, MouseDownEvent};

const WIDTH: f32 = 420.;

impl Tracklet {
    /// The centred "Accept invitation?" dialog, while one is waiting.
    pub(crate) fn render_invite_prompt(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prompt = self.nav.links.invite.as_mut()?;
        if prompt.focus_pending {
            prompt.focus_pending = false;
            window.focus(&prompt.cancel, cx);
        }
        let cancel = prompt.cancel.clone();
        let t = theme(cx);
        let account = self
            .lookup
            .users
            .get(&self.me)
            .map(|u| u.email.clone())
            .filter(|e| !e.is_empty());
        let who = account.unwrap_or_else(|| "your account".into());
        let server = self.sync.config().base_url.clone();
        let close = icon_btn("invite-close", "x", cx)
            .accessibility_label("Close")
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.dismiss_invite(window, cx)),
            )
            .into_any_element();
        let question = format!("An invitation to a workspace on {server} was opened.");
        let card = ui::alert_card(WIDTH, "Accept invitation?", question, close, cx)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(20.))
                    .py(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .text_size(t.text.body)
                    .text_color(t.colors.text_secondary)
                    .child(format!(
                        "An invitation link was opened. Accepting adds {who} to its workspace on \
                         {server} and switches to it."
                    ))
                    .child(
                        div()
                            .text_color(t.colors.text_tertiary)
                            .child("Only accept an invitation you were expecting."),
                    ),
            )
            .child(
                div()
                    .px(px(20.))
                    .pb(px(16.))
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        button("invite-cancel", "Cancel", BtnKind::Secondary, false, cx)
                            .track_focus(&cancel)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.dismiss_invite(window, cx)
                            })),
                    )
                    .child(
                        button(
                            "invite-accept",
                            "Accept invitation",
                            BtnKind::Primary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| this.confirm_invite(window, cx),
                        )),
                    ),
            );
        Some(
            deferred(
                div()
                    .id("invite-prompt")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .flex()
                    .items_start()
                    .justify_center()
                    .pt(px(200.))
                    // Bare-key shortcuts stay off while the prompt has the focus.
                    .key_context("FxMenu")
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        if ev.keystroke.key == "escape" {
                            this.dismiss_invite(window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            this.dismiss_invite(window, cx)
                        }),
                    )
                    .child(scrim(t.colors.overlay, "invite-scrim"))
                    .child(ui::enter(
                        focus_trap(div(), "invite-prompt", cx).child(card),
                        "invite-panel",
                        ui::motion::SLOW,
                        |el, d| el.opacity(d).mt(px(6. * (1. - d))),
                    )),
            )
            .with_priority(40)
            .into_any_element(),
        )
    }
}
