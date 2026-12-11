//! Notifications settings page: the desktop channel, email, and which kinds raise an alert.
//!
//! Owns: `Tracklet::render_notifications_page`.
//! Entry points: `notifications_page`.
//! Depends on: `widgets`, `prefs`.
use super::*;
use crate::i18n;
use ui::HoverRowExt as _;

impl Tracklet {
    /// Notifications page.
    pub(crate) fn render_notifications_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let prefs = self.settings.prefs.clone();
        let channel =
            |key: &'static str, title: &'static str, ic: &'static str, cx: &mut Context<Self>| {
                let on = prefs.notif_on(key);
                div()
                    .id(gpui::SharedString::from(format!("channel:{key}:{title}")))
                    .pressable_toggled(title, self.settings.prefs.notif_on(key))
                    .h(px(60.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .cursor_pointer()
                    .hover_row(cx)
                    .focusable()
                    .focus_visible(|s| s.bg(t.colors.row_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        // A browser asks only while a click is handled.
                        crate::platform::ask_notification_permission();
                        let cur = this.settings.prefs.notif_on(key);
                        this.settings_set_pref(
                            |p| {
                                p.notif.insert(key.into(), !cur);
                            },
                            cx,
                        )
                    }))
                    .child(
                        div()
                            .size(px(32.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(t.radii.lg)
                            .bg(t.colors.control)
                            .child(icon(ic, 16., t.colors.text_secondary)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(t.text.body)
                                    .font_weight(FontWeight(500.))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(t.text.small)
                                    .text_color(t.colors.text_tertiary)
                                    .child(div().size(px(5.)).rounded_full().bg(if on {
                                        t.colors.ok
                                    } else {
                                        t.colors.text_quaternary
                                    }))
                                    .child(if on {
                                        i18n::t(i18n::MAC_SETTINGS_ENABLED_FOR_ALL_NOTIFICATIONS)
                                    } else {
                                        i18n::t(i18n::MAC_SETTINGS_DISABLED)
                                    }),
                            ),
                    )
                    .child(icon("chevron-right", 14., t.colors.text_tertiary))
                    .into_any_element()
            };
        let sw =
            |key: &'static str, title: &'static str, desc: &'static str, cx: &mut Context<Self>| {
                let on = prefs.notif_on(key);
                setting_row(
                    title,
                    Some(desc),
                    toggle(
                        gpui::SharedString::from(format!("switch:{key}")),
                        on,
                        false,
                        cx,
                    )
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(format!("switch-{key}")))
                    })
                    .accessibility_label(title)
                    .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                        crate::platform::ask_notification_permission();
                        let cur = this.settings.prefs.notif_on(key);
                        this.settings_set_pref(
                            |p| {
                                p.notif.insert(key.into(), !cur);
                            },
                            cx,
                        )
                    }))
                    .into_any_element(),
                    cx,
                )
                .into_any_element()
            };
        let body = div()
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_NOTIFICATION_CHANNELS),
                Some(i18n::t(i18n::MAC_SETTINGS_CHOOSE_HOW_TO_BE_NOTIFIED_FOR)),
                cx,
            ))
            .child(card(
                vec![channel(
                    "desktop",
                    i18n::t(i18n::MAC_SETTINGS_DESKTOP),
                    "presentation",
                    cx,
                )],
                cx,
            ))
            .child(self.render_email_notifications(cx))
            .children(self.render_slack_notifications(cx))
            .child(
                section_head(
                    i18n::t(i18n::MAC_SETTINGS_ALERTS),
                    Some(i18n::t(
                        i18n::MAC_SETTINGS_WHICH_NOTIFICATIONS_ALSO_RAISE_AN_ALERT,
                    )),
                    cx,
                )
                .mt(px(45.)),
            )
            .child(card(
                vec![
                    sw(
                        "notify_assigned",
                        i18n::t(i18n::MAC_SETTINGS_ASSIGNMENTS),
                        i18n::t(i18n::MAC_SETTINGS_AN_ISSUE_IS_ASSIGNED_TO_YOU),
                        cx,
                    ),
                    sw(
                        "notify_mention",
                        i18n::t(i18n::MAC_SETTINGS_MENTIONS),
                        i18n::t(i18n::MAC_SETTINGS_SOMEONE_MENTIONS_YOU),
                        cx,
                    ),
                    sw(
                        "notify_status",
                        i18n::t(i18n::MAC_SETTINGS_STATUS_CHANGES),
                        i18n::t(i18n::MAC_SETTINGS_YOUR_ISSUE_MOVES_TO_ANOTHER_STATUS),
                        cx,
                    ),
                    sw(
                        "notify_comment",
                        i18n::t(i18n::MAC_SETTINGS_COMMENTS),
                        i18n::t(i18n::MAC_SETTINGS_A_COMMENT_IS_ADDED_TO_YOUR),
                        cx,
                    ),
                    sw(
                        "notify_reaction",
                        i18n::t(i18n::MAC_SETTINGS_REACTIONS),
                        i18n::t(i18n::MAC_SETTINGS_SOMEONE_REACTS_TO_YOUR_ISSUE_OR),
                        cx,
                    ),
                ],
                cx,
            ));
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_NOTIFICATIONS),
            true,
            body.into_any_element(),
            cx,
        )
    }
}
