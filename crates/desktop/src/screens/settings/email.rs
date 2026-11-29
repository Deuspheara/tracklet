//! The email part of the Notifications page: on or off, as they come or gathered, and which
//! kinds.
//!
//! Owns: `render_email_notifications`. Entry points: the Notifications page.
//! Depends on: `app/actions/email_prefs.rs`.
use super::*;
use model::NOTIFICATION_REMINDER;

/// The kinds offered, as `(switch id, Notification.kind, title, description)`.
const KINDS: [(&str, i64, &str, &str); 6] = [
    (
        "switch:email-assigned",
        0,
        "Assignments",
        "An issue is assigned to you",
    ),
    (
        "switch:email-mention",
        1,
        "Mentions",
        "Someone mentions you",
    ),
    (
        "switch:email-comment",
        3,
        "Comments",
        "A comment is added to your issue",
    ),
    (
        "switch:email-status",
        2,
        "Status changes",
        "Your issue moves to another status",
    ),
    (
        "switch:email-reaction",
        model::NOTIFICATION_REACTION,
        "Reactions",
        "Someone reacts to your issue or comment",
    ),
    (
        "switch:email-reminder",
        NOTIFICATION_REMINDER,
        "Reminders",
        "A reminder you set is due",
    ),
];

impl Tracklet {
    pub(super) fn render_email_notifications(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let prefs = self.email_prefs();
        let on = toggle("switch:email", prefs.enabled, false, cx)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("switch-email".to_string()))
            })
            .accessibility_label("Email notifications")
            .on_change(ui::changed(cx, |this: &mut Self, _, _, cx| {
                this.set_email_prefs(|p| p.enabled = !p.enabled, cx)
            }));
        let about = "What you have not read in the app is mailed to your address";
        let mut rows = vec![
            setting_row(
                "Email notifications",
                Some(about),
                on.into_any_element(),
                cx,
            )
            .into_any_element(),
        ];
        if prefs.enabled {
            let mut bar = segmented_bar("seg-email-delivery", cx);
            for (i, (label, digest)) in [("As they come", false), ("Digest", true)]
                .into_iter()
                .enumerate()
            {
                let choice = segment(("email-delivery", i), label, prefs.digest == digest, cx)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_email_prefs(|p| p.digest = digest, cx)
                    }));
                bar = bar.child(choice);
            }
            let how = if prefs.digest {
                "Gathered: urgent things after 15 minutes, the rest after 2 hours"
            } else {
                "A minute after they happen"
            };
            rows.push(
                setting_row("Delivery", Some(how), bar.into_any_element(), cx).into_any_element(),
            );
            for (id, kind, title, desc) in KINDS {
                let bit = 1i64 << kind;
                let switch = toggle(id, prefs.kinds & bit != 0, false, cx)
                    .accessibility_label(format!("Email: {title}"))
                    .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                        this.set_email_prefs(|p| p.kinds ^= bit, cx)
                    }));
                rows.push(
                    setting_row(title, Some(desc), switch.into_any_element(), cx)
                        .into_any_element(),
                );
            }
        }
        div()
            .child(
                section_head(
                    "Email",
                    Some(
                        "Sent by your Tracklet server. A digest leaves out what you already read.",
                    ),
                    cx,
                )
                .mt(px(45.)),
            )
            .child(card(rows, cx))
            .into_any_element()
    }
}
