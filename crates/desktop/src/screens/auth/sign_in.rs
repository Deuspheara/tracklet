//! Email sign-in behaviour: the code screen (submit, resend countdown), emailed links (offer,
//! confirm) and the answers and errors of `root`.
//!
//! Owns: `impl AuthView` sign-in mutations, their error lines.
//! Entry points: `link_sent`, `offer_sign_in`, `link_preview`, `fail`, `submit_code`,
//! `confirm_link`, `resend`, `signed_out`.
//! Depends on: `state`.
use super::state::*;
use crate::i18n::{self, t};
use gpui::{Context, Window};
use std::time::Duration;
use web_time::Instant;

impl AuthView {
    /// The server accepted the request for a sign-in mail.
    pub fn link_sent(&mut self, email: String, window: &mut Window, cx: &mut Context<Self>) {
        // The user went elsewhere while the request was under way.
        if !matches!(self.step, Step::Email | Step::Code) {
            return;
        }
        let again = self.step == Step::Code;
        self.busy = false;
        self.error = None;
        self.expired = false;
        self.sent_to = email;
        self.resend_at = Some(Instant::now() + Duration::from_secs(RESEND_SECS));
        if again {
            self.code.update(cx, |i, cx| i.set_text("", cx));
            self.banner = Some(t(i18n::AUTH_CODE_RESENT).into());
        } else {
            self.code.update(cx, |i, cx| i.set_text("", cx));
            self.goto(Step::Code, window, cx);
            // Tick the resend countdown once a second while the code screen is up.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    let alive = this.update(cx, |t, cx| {
                        if t.step == Step::Code {
                            cx.notify();
                        }
                        t.step == Step::Code
                    });
                    if !matches!(alive, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        }
        cx.notify();
    }

    /// Enter on the code screen: the typed code, or a pasted link.
    pub(crate) fn submit_code(&mut self, cx: &mut Context<Self>) {
        let typed = self.code.read(cx).text().trim().to_string();
        let event = if let Some(token) = sign_in_token_from(&typed) {
            Some(AuthEvent::UseLink { token })
        } else {
            code_from(&typed).map(|code| AuthEvent::Verify {
                email: self.sent_to.clone(),
                code,
            })
        };
        match event {
            Some(e) => {
                self.error = None;
                self.busy = true;
                cx.emit(e);
            }
            None => {
                let m = if typed.is_empty() {
                    t(i18n::AUTH_CODE_MISSING)
                } else {
                    t(code_shape())
                };
                self.error = Some((Field::Code, m.into()));
            }
        }
        cx.notify();
    }

    /// A `tracklet://auth/` link was opened (untrusted). Signed out: ask whose it is and show the
    /// confirmation. Signed in already (onboarding): say so and drop it.
    pub fn offer_sign_in(&mut self, token: String, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(
            self.step,
            Step::Landing | Step::Email | Step::Code | Step::Browser | Step::Link
        ) {
            self.banner = Some(t(i18n::AUTH_BANNER_ALREADY_SIGNED_IN).into());
            cx.notify();
            return;
        }
        self.goto(Step::Link, window, cx);
        self.link = Some(LinkOffer {
            token: token.clone(),
            email: None,
        });
        self.busy = true;
        cx.emit(AuthEvent::PeekLink { token });
    }

    /// The server's answer to "whose link is this?".
    pub fn link_preview(
        &mut self,
        token: &str,
        email: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        // An answer about a link that was cancelled or replaced changes nothing.
        if self.step != Step::Link || self.link.as_ref().is_none_or(|l| l.token != token) {
            return;
        }
        match email {
            Ok(email) => {
                self.busy = false;
                if let Some(l) = &mut self.link {
                    l.email = Some(email);
                }
                cx.notify();
            }
            Err(m) => self.fail(m, cx),
        }
    }

    /// The button of the link screen: sign in, or ask again when the server could not be reached.
    pub(crate) fn confirm_link(&mut self, cx: &mut Context<Self>) {
        let Some(link) = &self.link else { return };
        let token = link.token.clone();
        let event = match link.email {
            Some(_) => AuthEvent::UseLink { token },
            None => AuthEvent::PeekLink { token },
        };
        self.error = None;
        self.busy = true;
        cx.emit(event);
        cx.notify();
    }

    /// A request failed: show `msg` under the field of the current step (or as a banner).
    pub fn fail(&mut self, msg: String, cx: &mut Context<Self>) {
        self.busy = false;
        let lower = msg.to_lowercase();
        // These screens have no field to hang an error under.
        if self.step == Step::Browser && lower.contains("invalid or expired") {
            self.banner = Some(t(i18n::AUTH_BROWSER_EXPIRED).into());
            self.error = None;
        } else if matches!(self.step, Step::Landing | Step::Browser)
            || lower.contains("too many")
            || lower.contains("rate limit")
            || lower.contains("reach")
            || msg == t(i18n::MAC_ONBOARDING_TOO_MANY_ATTEMPTS)
            || msg.starts_with(t(i18n::MAC_ONBOARDING_CANNOT_REACH).trim_end_matches("{error}"))
        {
            self.banner = Some(msg);
            self.error = None;
        } else {
            let f = match self.step {
                Step::Code => Field::Code,
                Step::Link => Field::Link,
                Step::Workspace => Field::WsSlug,
                Step::Team => Field::TeamKey,
                Step::Invite => Field::Invites,
                Step::Join => Field::JoinCode,
                _ => Field::Email,
            };
            let refused = lower.contains("invalid or expired");
            self.expired = self.step == Step::Code && refused;
            let msg = match f {
                Field::Code if refused => t(i18n::AUTH_CODE_REFUSED).into(),
                Field::Link if refused => t(i18n::AUTH_LINK_REFUSED).into(),
                _ => msg,
            };
            self.banner = None;
            self.error = Some((f, msg));
        }
        cx.notify();
    }

    /// The session ended (logged out, or refused by the server): the first screen, saying why.
    pub fn signed_out(&mut self, banner: String, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_onboarding(cx);
        for input in [&self.email, &self.code] {
            input.update(cx, |i, cx| i.set_text("", cx));
        }
        self.sent_to.clear();
        self.resend_at = None;
        self.link = None;
        self.expired = false;
        self.goto(Step::Landing, window, cx);
        self.banner = Some(banner);
    }

    /// Ask for another mail.
    pub(crate) fn resend(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.sent_to.is_empty() {
            return;
        }
        self.busy = true;
        self.error = None;
        self.banner = None;
        cx.emit(AuthEvent::SendLink {
            email: self.sent_to.clone(),
        });
        cx.notify();
    }

    /// Seconds until another mail may be asked for.
    pub(crate) fn resend_remaining(&self) -> Option<u64> {
        self.resend_at.map(|t| {
            t.checked_duration_since(Instant::now())
                .map_or(0, |d| d.as_secs() + 1)
        })
    }
}
