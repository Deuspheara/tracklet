//! The email part of the Notifications page: on or off, as they come or gathered, and which
//! kinds.
//!
//! Owns: `render_email_notifications`. Entry points: the Notifications page.
//! Depends on: `app/actions/email_prefs.rs`.
use super::*;
use crate::i18n;
use model::NOTIFICATION_REMINDER;

/// The kinds offered, as `(switch id, Notification.kind, title, description)`.
const KINDS: [(&str, i64, i18n::Msg, i18n::Msg); 6] = [
    (
        "switch:email-assigned",
        0,
        i18n::MAC_SETTINGS_EMAIL_ASSIGNMENTS,
        i18n::MAC_SETTINGS_EMAIL_ASSIGNMENTS_ABOUT,
    ),
    (
        "switch:email-mention",
        1,
        i18n::MAC_SETTINGS_EMAIL_MENTIONS,
        i18n::MAC_SETTINGS_EMAIL_MENTIONS_ABOUT,
    ),
    (
        "switch:email-comment",
        3,
        i18n::MAC_SETTINGS_EMAIL_COMMENTS,
        i18n::MAC_SETTINGS_EMAIL_COMMENTS_ABOUT,
    ),
    (
        "switch:email-status",
        2,
        i18n::MAC_SETTINGS_EMAIL_STATUS_CHANGES,
        i18n::MAC_SETTINGS_EMAIL_STATUS_CHANGES_ABOUT,
    ),
    (
        "switch:email-reaction",
        model::NOTIFICATION_REACTION,
        i18n::MAC_SETTINGS_EMAIL_REACTIONS,
        i18n::MAC_SETTINGS_EMAIL_REACTIONS_ABOUT,
    ),
    (
        "switch:email-reminder",
        NOTIFICATION_REMINDER,
        i18n::MAC_SETTINGS_EMAIL_REMINDERS,
        i18n::MAC_SETTINGS_EMAIL_REMINDERS_ABOUT,
    ),
];

impl Tracklet {
    pub(super) fn render_email_notifications(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let prefs = self.email_prefs();
        let on = toggle("switch:email", prefs.enabled, false, cx)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("switch-email".to_string()))
            })
            .accessibility_label(i18n::t(i18n::MAC_SETTINGS_EMAIL_NOTIFICATIONS))
            .on_change(ui::changed(cx, |this: &mut Self, _, _, cx| {
                this.set_email_prefs(|p| p.enabled = !p.enabled, cx)
            }));
        let about = i18n::t(i18n::MAC_SETTINGS_WHAT_YOU_HAVE_NOT_READ_IN);
        let mut rows = vec![
            setting_row(
                i18n::t(i18n::MAC_SETTINGS_EMAIL_NOTIFICATIONS),
                Some(about),
                on.into_any_element(),
                cx,
            )
            .into_any_element(),
        ];
        if prefs.enabled {
            let mut bar = segmented_bar("seg-email-delivery", cx);
            for (i, (label, digest)) in [
                (i18n::t(i18n::MAC_MENU_AS_THEY_COME), false),
                (i18n::t(i18n::MAC_MENU_DIGEST), true),
            ]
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
                i18n::t(i18n::MAC_SETTINGS_GATHERED_URGENT_THINGS_AFTER15_MINUTES)
            } else {
                i18n::t(i18n::MAC_SETTINGS_A_MINUTE_AFTER_THEY_HAPPEN)
            };
            rows.push(
                setting_row(
                    i18n::t(i18n::MAC_SETTINGS_DELIVERY),
                    Some(how),
                    bar.into_any_element(),
                    cx,
                )
                .into_any_element(),
            );
            for (id, kind, title, desc) in KINDS {
                let bit = 1i64 << kind;
                let switch = toggle(id, prefs.kinds & bit != 0, false, cx)
                    .accessibility_label(i18n::fill(
                        i18n::t(i18n::MAC_SETTINGS_EMAIL_FOR),
                        "title",
                        i18n::t(title),
                    ))
                    .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                        this.set_email_prefs(|p| p.kinds ^= bit, cx)
                    }));
                rows.push(
                    setting_row(
                        i18n::t(title),
                        Some(i18n::t(desc)),
                        switch.into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                );
            }
        }
        div()
            .child(
                section_head(
                    i18n::t(i18n::MAC_SETTINGS_EMAIL),
                    Some(i18n::t(i18n::MAC_SETTINGS_SENT_BY_YOUR_TRACKLET_SERVER_A)),
                    cx,
                )
                .mt(px(45.)),
            )
            .child(card(rows, cx))
            .into_any_element()
    }
}
