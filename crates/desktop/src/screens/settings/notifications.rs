//! Notifications settings page: the desktop channel, email, and which kinds raise an alert.
//!
//! Owns: `Tracklet::render_notifications_page`.
//! Entry points: `notifications_page`.
//! Depends on: `widgets`, `prefs`.
use super::*;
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
                                        "Enabled for all notifications"
                                    } else {
                                        "Disabled"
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
                "Notification channels",
                Some("Choose how to be notified for workspace activity. Notifications will always go to your Tracklet inbox."),
                cx,
            ))
            .child(card(
                vec![
                    channel("desktop", "Desktop", "presentation", cx),
                ],
                cx,
            ))
            .child(self.render_email_notifications(cx))
            .children(self.render_slack_notifications(cx))
            .child(
                section_head(
                    "Alerts",
                    Some("Which notifications also raise an alert while you work. All of them reach your inbox."),
                    cx,
                )
                .mt(px(45.)),
            )
            .child(card(
                vec![
                    sw("notify_assigned", "Assignments", "An issue is assigned to you", cx),
                    sw("notify_mention", "Mentions", "Someone mentions you", cx),
                    sw("notify_status", "Status changes", "Your issue moves to another status", cx),
                    sw("notify_comment", "Comments", "A comment is added to your issue", cx),
                    sw("notify_reaction", "Reactions", "Someone reacts to your issue or comment", cx),
                ],
                cx,
            ));
        self.render_settings_frame("Notifications", true, body.into_any_element(), cx)
    }
}
