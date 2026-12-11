//! Preferences settings page (appearance, behaviour toggles).
//!
//! Owns: `Tracklet::render_preferences_page`.
//! Entry points: `preferences_page` (dispatched from `settings/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Preferences page.
    pub(crate) fn render_preferences_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.settings.prefs.clone();
        let theme_seg = segmented_bar("seg-theme", cx).children(
            [
                (
                    "pref-theme-system",
                    "system",
                    i18n::t(i18n::MAC_SETTINGS_SYSTEM),
                ),
                (
                    "pref-theme-light",
                    "light",
                    i18n::t(i18n::MAC_SETTINGS_LIGHT),
                ),
                ("pref-theme-dark", "dark", i18n::t(i18n::MAC_SETTINGS_DARK)),
            ]
            .map(|(id, k, label)| {
                segment(id, label, p.theme == k, cx)
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.settings_set_pref(|p| p.theme = k.into(), cx)
                    }))
            }),
        );
        let font_seg = segmented_bar("seg-font", cx).children(
            [
                (
                    "pref-font-small",
                    "small",
                    i18n::t(i18n::MAC_SETTINGS_SMALL),
                ),
                (
                    "pref-font-default",
                    "default",
                    i18n::t(i18n::MAC_SETTINGS_DEFAULT),
                ),
                (
                    "pref-font-large",
                    "large",
                    i18n::t(i18n::MAC_SETTINGS_LARGE),
                ),
            ]
            .map(|(id, k, label)| {
                segment(id, label, p.font == k, cx)
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.settings_set_pref(|p| p.font = k.into(), cx)
                    }))
            }),
        );
        let body = div()
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_INTERFACE_AND_THEME),
                Some(i18n::t(
                    i18n::MAC_SETTINGS_CHOOSE_HOW_TRACKLET_LOOKS_ON_THIS,
                )),
                cx,
            ))
            .child(card(
                vec![
                    setting_row(
                        i18n::t(i18n::MAC_SETTINGS_THEME),
                        Some(i18n::t(
                            i18n::MAC_SETTINGS_SYSTEM_FOLLOWS_YOUR_OPERATING_SYSTEM_APPEARANCE,
                        )),
                        theme_seg.into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                    setting_row(
                        i18n::t(i18n::MAC_SETTINGS_FONT_SIZE),
                        Some(i18n::t(i18n::MAC_SETTINGS_SCALES_TEXT_THROUGHOUT_THE_APP)),
                        font_seg.into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            ))
            .child(self.render_agent_preferences(cx))
            .child(self.render_shortcut_preferences(cx))
            // Only an app that updates itself has anything to choose.
            .when(crate::services::updater::available(), |d| {
                d.child(self.render_update_preferences(cx))
            })
            // Only a build that reports crashes (an official one).
            .when(crate::services::crash_reports::available(), |d| {
                d.child(self.render_privacy_preferences(cx))
            });
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_PREFERENCES),
            true,
            body.into_any_element(),
            cx,
        )
    }
    /// The shortcut that works while another app is in front.
    fn render_shortcut_preferences(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let on = self.settings.prefs.global_new_issue;
        let switch = toggle("pref-global-new", on, false, cx)
            .accessibility_label(i18n::t(i18n::MAC_SETTINGS_NEW_ISSUE_FROM_ANY_APP))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.set_global_shortcut(!on, cx)
            }));
        let control = div()
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pref-global-new".to_string()))
            })
            .child(switch);
        let desc = i18n::fill(
            i18n::t(i18n::MAC_SETTINGS_STARTS_ANEW_ISSUE_WHILE_ANOTHER),
            "shortcut",
            crate::services::global_hotkey::SHORTCUT,
        );
        let row = setting_row(
            i18n::t(i18n::MAC_SETTINGS_NEW_ISSUE_FROM_ANY_APP),
            Some(&desc),
            control.into_any_element(),
            cx,
        );
        div()
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_GLOBAL_SHORTCUT),
                None,
                cx,
            ))
            .child(card(vec![row.into_any_element()], cx))
    }

    /// Which updates the app is offered.
    fn render_update_preferences(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let on = self.settings.prefs.follows_betas();
        let switch = toggle("pref-beta-updates", on, false, cx)
            .accessibility_label(i18n::t(i18n::MAC_SETTINGS_BETA_UPDATES))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                crate::services::updater::follow_betas(!on);
                this.settings_set_pref(|p| p.beta_updates = Some(!on), cx)
            }));
        let control = div()
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pref-beta-updates".to_string()))
            })
            .child(switch);
        let row = setting_row(
            i18n::t(i18n::MAC_SETTINGS_BETA_UPDATES),
            Some(i18n::t(
                i18n::MAC_SETTINGS_ALSO_INSTALL_TEST_VERSIONS_OF_TRACKLET,
            )),
            control.into_any_element(),
            cx,
        );
        div()
            .child(section_head(i18n::t(i18n::MAC_SETTINGS_UPDATES), None, cx))
            .child(card(vec![row.into_any_element()], cx))
    }

    /// Crash reports: on by default in official builds; off holds at once.
    fn render_privacy_preferences(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let on = self.settings.prefs.sends_crash_reports();
        let switch = toggle("pref-crash-reports", on, false, cx)
            .accessibility_label(i18n::t(i18n::MAC_SETTINGS_SEND_CRASH_REPORTS))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                crate::services::crash_reports::set_enabled(!on);
                this.settings_set_pref(|p| p.crash_reports = Some(!on), cx)
            }));
        let control = div()
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pref-crash-reports".to_string()))
            })
            .child(switch);
        let row = setting_row(
            i18n::t(i18n::MAC_SETTINGS_SEND_CRASH_REPORTS),
            Some(CRASH_REPORTS_TEXT),
            control.into_any_element(),
            cx,
        );
        div()
            .child(section_head(i18n::t(i18n::MAC_SETTINGS_PRIVACY), None, cx))
            .child(card(vec![row.into_any_element()], cx))
    }

    pub(crate) fn set_global_shortcut(&mut self, on: bool, cx: &mut Context<Self>) {
        if crate::services::global_hotkey::set_enabled(on) {
            self.settings_set_pref(|p| p.global_new_issue = on, cx);
        } else {
            self.settings_toast(i18n::t(
                i18n::MAC_SETTINGS_THE_SYSTEM_REFUSED_THE_SHORTCUT_ANOTHER,
            ));
            cx.notify();
        }
    }
}

/// The privacy line under i18n::t(i18n::MAC_SETTINGS_SEND_CRASH_REPORTS) (docs/sentry.md, "What leaves a device").
pub(crate) const CRASH_REPORTS_TEXT: &str = "When Tracklet crashes, send a technical report to its \
     developers: where in the code it stopped and on which macOS. Text you typed is masked, and \
     nothing about you or your workspace is sent.";

/// Whether crash reports are sent, as last chosen (read when reporting starts, and again by the
/// crash reporter before it sends).
pub(crate) fn crash_reports_wanted() -> bool {
    saved_prefs().unwrap_or_default().sends_crash_reports()
}

/// Whether updates include the betas, as last chosen (read before the updater starts).
pub(crate) fn beta_updates_wanted() -> bool {
    saved_prefs().unwrap_or_default().follows_betas()
}

/// Whether the saved preferences ask for the global shortcut (read before the window opens).
pub(crate) fn global_shortcut_wanted() -> bool {
    saved_prefs().is_some_and(|p| p.global_new_issue)
}
