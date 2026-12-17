//! Signing in with a passkey through the browser: the waiting screen and its two entry points.
//!
//! Owns: `AuthView::{start_browser_sign_in, offer_grant, set_browser_sign_in, render_browser}`.
//! Entry points: the landing button (`landing`), `root::external` (the code coming back).
//! Depends on: `widgets`, `state`, `services::app_grant`.
use super::state::*;
use super::widgets::*;
use crate::i18n::{self, t};
use crate::services::app_grant;
use gpui::{
    ClickEvent, Context, Div, IntoElement, ParentElement, Styled, Window, div, prelude::*, px,
};

impl AuthView {
    /// Whether the server being signed in to can do this.
    pub fn set_browser_sign_in(&mut self, available: bool, cx: &mut Context<Self>) {
        if self.browser_sign_in != available {
            self.browser_sign_in = available;
            cx.notify();
        }
    }

    /// Show the waiting screen and return the secret of this attempt (the same one when the page
    /// is opened again, so either page works).
    pub fn start_browser_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) -> String {
        if self.step != Step::Browser {
            self.goto(Step::Browser, window, cx);
        }
        self.banner = None;
        cx.notify();
        self.verifier
            .get_or_insert_with(app_grant::new_verifier)
            .clone()
    }

    /// A `tracklet://signin/` link was opened (untrusted). Only the sign-in this app is waiting
    /// for takes it: the code is useless without the secret held here.
    pub fn offer_grant(&mut self, code: String, window: &mut Window, cx: &mut Context<Self>) {
        // A code is already being traded: a second link changes nothing.
        if self.busy && self.step == Step::Browser {
            return;
        }
        match (&self.verifier, self.step) {
            (Some(verifier), Step::Browser) => {
                let verifier = verifier.clone();
                self.banner = None;
                self.busy = true;
                cx.emit(AuthEvent::ExchangeGrant { code, verifier });
            }
            (_, Step::Landing | Step::Email | Step::Code | Step::Link) => {
                self.goto(Step::Landing, window, cx);
                self.banner = Some(t(i18n::AUTH_BROWSER_EXPIRED).into());
            }
            _ => self.banner = Some(t(i18n::AUTH_BANNER_ALREADY_SIGNED_IN).into()),
        }
        cx.notify();
    }

    /// Body column of the Browser step.
    pub(crate) fn render_browser(&mut self, cx: &mut Context<Self>) -> Div {
        let line = div()
            .child(t(i18n::AUTH_BROWSER_TEXT).to_string())
            .into_any_element();
        let mut col = div()
            .flex()
            .flex_col()
            .items_center()
            .child(self.render_logo())
            .child(self.render_heading(t(i18n::AUTH_BROWSER_TITLE), cx))
            .child(self.render_paragraph(vec![line], cx))
            .children(self.render_server_line(cx))
            .child(div().h(px(32.)));
        if let Some(b) = self.render_banner(cx) {
            col = col.child(b);
        }
        col.child(
            action_button(
                "browser-again",
                t(i18n::AUTH_BROWSER_AGAIN),
                Look::Neutral,
                self.busy,
                COL_W,
                49.,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                if !this.busy {
                    cx.emit(AuthEvent::BrowserSignIn);
                }
            })),
        )
        .child(div().h(px(24.)))
        .child(
            text_link("browser-cancel", t(i18n::AUTH_LINK_CANCEL), cx).on_click(cx.listener(
                |this, _: &ClickEvent, w, cx| {
                    this.busy = false;
                    this.back(w, cx)
                },
            )),
        )
    }
}
