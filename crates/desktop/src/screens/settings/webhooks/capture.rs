//! Capture-only server answers and open states of the webhooks page
//! (`--route settings-webhooks [--state hooks-empty|hooks-unconfigured|hooks-new|hooks-secret|
//! hooks-menu]`).
//!
//! Owns: `Tracklet::webhooks_capture`. Entry points: called by `settings_capture`.
//! Not allowed: requests.
use super::super::*;
use crate::services::api_webhooks::{Attempt, Webhook, WebhookList, WebhookSecret};

impl Tracklet {
    /// Seed the list and open what `state` names.
    pub(crate) fn webhooks_capture(
        &mut self,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hook = |n: u128, url: &str, events, latest: Option<(i64, &str, bool)>| Webhook {
            id: Uuid::from_u128(n),
            url: url.into(),
            events,
            enabled: n != 3,
            creator_is_admin: true,
            waiting: if n == 2 { 4 } else { 0 },
            failed: 0,
            latest: latest.map(|(minutes, outcome, ok)| Attempt {
                at: display_now_ms() - minutes * 60_000,
                outcome: outcome.into(),
                ok,
            }),
        };
        let hooks = vec![
            hook(
                1,
                "https://hooks.acme.test/tracklet",
                [true; 3],
                Some((2, "HTTP 200", true)),
            ),
            hook(
                2,
                "https://ci.acme.test/events/issues",
                [true, false, false],
                Some((9, "HTTP 502", false)),
            ),
            hook(3, "https://old.acme.test/inbox", [false, true, false], None),
        ];
        let list = WebhookList {
            configured: state != Some("hooks-unconfigured"),
            hooks: if state == Some("hooks-empty") {
                vec![]
            } else {
                hooks
            },
        };
        let seq = self.settings.webhooks.list.begin();
        self.settings.webhooks.list.finish(seq, Ok(vec![list]));
        match state {
            Some("hooks-new") => self.open_webhook_dialog(None, window, cx),
            Some("hooks-secret") => {
                let secret = format!("tlwh_{}", "3fa9c1d07b6e4a52".repeat(4));
                self.settings.dialog = Some(Dialog::WebhookSecret(WebhookSecret(secret)));
            }
            Some("hooks-menu") => {
                self.settings.menu = Some(Menu::Webhook(Uuid::from_u128(1)));
            }
            _ => {}
        }
    }
}
