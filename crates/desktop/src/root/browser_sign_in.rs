//! Passkeys through the browser: asks the server whether it can, opens its page, and trades the
//! code that comes back for a session.
//!
//! Owns: `Root::{ask_sign_in_options, open_browser_sign_in, exchange_grant}`.
//! Not allowed: parsing links (`services::deep_link`) or drawing (`screens/auth/browser`).
use super::Root;
use crate::services::app_grant;
use gpui::{Context, Window};
use std::time::Duration;

impl Root {
    /// Once per server: without an answer saying yes (older server, no domain name, unreachable),
    /// there is no passkey button and email sign-in is unchanged.
    pub(super) fn ask_sign_in_options(&mut self, cx: &mut Context<Self>) {
        if crate::platform::WEB || self.options_of.as_deref() == Some(self.server.as_str()) {
            return;
        }
        let server = self.server.clone();
        self.options_of = Some(server.clone());
        self.auth
            .update(cx, |a, cx| a.set_browser_sign_in(false, cx));
        let url = format!("{server}/api/web/auth/options");
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let asked = rt.spawn(async move {
                let answer = reqwest::Client::new()
                    .get(url)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .ok()?
                    .error_for_status()
                    .ok()?;
                answer.json::<serde_json::Value>().await.ok()
            });
            let options = asked.await.ok().flatten().unwrap_or_default();
            let can = options["passkeys"] == true && options["app_sign_in"] == true;
            let _ = this.update(cx, |t, cx| {
                if t.server == server {
                    t.auth.update(cx, |a, cx| a.set_browser_sign_in(can, cx));
                }
            });
        })
        .detach();
    }

    pub(super) fn open_browser_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let verifier = self
            .auth
            .update(cx, |a, cx| a.start_browser_sign_in(window, cx));
        cx.open_url(&app_grant::page_url(&self.server, &verifier));
    }

    /// `POST /auth/app-grant`.
    pub(super) fn exchange_grant(
        &mut self,
        code: String,
        verifier: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let f = self.post(
            "/auth/app-grant",
            serde_json::json!({ "code": code, "verifier": verifier }),
        );
        let auth = self.auth.clone();
        cx.spawn_in(window, async move |this, cx| {
            let r = f.await;
            let _ = this.update_in(cx, |t, window, cx| match r {
                Ok(j) => t.got_session(j, window, cx),
                Err(e) => auth.update(cx, |a, cx| a.fail(e, cx)),
            });
        })
        .detach();
    }
}
