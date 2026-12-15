//! The parts of the GitHub page about the connection itself: what is missing, connecting, the
//! steps to follow in GitHub with the latest delivery, how issues are named, and removing it.
//!
//! Owns: `render_github_{unconfigured,connect,setup,naming,danger}`.
//! Entry points: called by `render_github_page`.
//! Depends on: `services::api_github`, `widgets`.
use super::super::*;
use super::probed;
use crate::data::ago;
use crate::i18n;
use crate::services::api_github::GithubStatus;
use gpui::Div;

/// A paragraph of quiet text.
fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .text_size(t.text.small)
        .line_height(px(18.))
        .text_color(t.colors.text_meta)
        .child(text.into())
}

/// Text to type or paste somewhere else.
fn code(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .min_w_0()
        .px(px(8.))
        .py(px(5.))
        .rounded(t.radii.md)
        .border_1()
        .border_color(t.colors.border_strong)
        .bg(t.colors.input)
        .font_family(ui::FONT_MONO)
        .text_size(t.text.small)
        .line_height(px(18.))
        .text_color(t.colors.text)
        .child(text.into())
}

/// One numbered step: what to do, with an optional value or control under it.
fn step(n: usize, text: &'static str, extra: Option<AnyElement>, cx: &App) -> AnyElement {
    let t = theme(cx);
    div()
        .p(px(12.))
        .flex()
        .gap(px(12.))
        .child(
            div()
                .size(px(20.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(t.colors.accent_soft)
                .text_size(t.text.small)
                .text_color(t.colors.accent)
                .child(n.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(t.text.body)
                        .line_height(px(20.))
                        .text_color(t.colors.text)
                        .child(text),
                )
                .children(extra),
        )
        .into_any_element()
}

/// One line saying how deliveries are going.
fn status_line(icon_name: &'static str, tone: gpui::Hsla, text: String, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex()
        .gap(px(8.))
        .child(div().pt(px(2.)).child(icon(icon_name, 14., tone)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(t.colors.text_secondary)
                .child(text),
        )
}

impl Tracklet {
    /// The server lacks the key secrets are made from.
    pub(super) fn render_github_unconfigured(&self, cx: &mut Context<Self>) -> Div {
        let again = button(
            "gh-again",
            i18n::t(i18n::MAC_INTEGRATIONS_CHECK_AGAIN),
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_github(cx)));
        div()
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_SERVER_SETUP_NEEDED),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_THE_SERVER_HAS_NO_KEY_TO)),
                cx,
            ))
            .child(card(
                vec![
                    div()
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(note(i18n::t(i18n::MAC_INTEGRATIONS_ADD_SECRET_KEY), cx))
                        .child(code("SECRET_KEY=<output of: openssl rand -hex 32>", cx))
                        .child(note(
                            i18n::t(i18n::MAC_INTEGRATIONS_THE_STEPS_ARE_IN_DEPLOY_README),
                            cx,
                        ))
                        .into_any_element(),
                ],
                cx,
            ))
            .child(div().mt(px(12.)).flex().child(probed(again, "gh-again")))
    }

    pub(super) fn render_github_connect(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.settings.busy;
        let label = if busy {
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECTING)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_GITHUB)
        };
        let connect = button("gh-connect", label, BtnKind::Primary, busy, cx).on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| this.create_github_secret(false, cx)),
        );
        div().mt(px(24.)).child(card(
            vec![
                setting_row(
                    i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_AREPOSITORY),
                    Some(i18n::t(i18n::MAC_INTEGRATIONS_CREATES_WEBHOOK)),
                    probed(connect, "gh-connect").into_any_element(),
                    cx,
                )
                .into_any_element(),
            ],
            cx,
        ))
    }

    pub(super) fn render_github_setup(&self, s: &GithubStatus, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let url = s.webhook_url.clone().unwrap_or_default();
        let copied = url.clone();
        let copy = button(
            "gh-copy-url",
            i18n::t(i18n::MAC_INTEGRATIONS_COPY),
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()));
            this.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOK_URL_COPIED));
            cx.notify();
        }));
        let address = div()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(code(url, cx).flex_1())
            .child(probed(copy, "gh-copy-url"));
        let steps = vec![
            step(
                1,
                i18n::t(i18n::MAC_INTEGRATIONS_STEP_OPEN_REPOSITORY),
                None,
                cx,
            ),
            step(
                2,
                i18n::t(i18n::MAC_INTEGRATIONS_PAYLOAD_URL),
                Some(address.into_any_element()),
                cx,
            ),
            step(
                3,
                i18n::t(i18n::MAC_INTEGRATIONS_CONTENT_TYPE),
                Some(code("application/json", cx).into_any_element()),
                cx,
            ),
            step(
                4,
                i18n::t(i18n::MAC_INTEGRATIONS_SECRET_PASTE_THE_ONE_SHOWN_WHEN),
                None,
                cx,
            ),
            step(5, i18n::t(i18n::MAC_INTEGRATIONS_STEP_EVENTS), None, cx),
        ];
        let mut lines = div().flex().flex_col().gap(px(6.));
        lines = lines.child(match &s.last_delivery {
            Some((at, what)) => {
                let when = match ago(*at) {
                    a if a == i18n::t(i18n::MAC_DATA_NOW) => {
                        i18n::t(i18n::MAC_INTEGRATIONS_JUST_NOW).to_string()
                    }
                    a => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_AGO), "time", a),
                };
                status_line(
                    "circle-check",
                    t.colors.ok,
                    i18n::fill(
                        &i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_LAST_DELIVERY), "when", when),
                        "what",
                        what,
                    ),
                    cx,
                )
            }
            None => status_line(
                "circle-dashed",
                t.colors.text_tertiary,
                i18n::t(i18n::MAC_INTEGRATIONS_NO_DELIVERY_YET_GITHUB_SENDS_A).into(),
                cx,
            ),
        });
        let refused = s
            .rejected_at
            .is_some_and(|r| s.last_delivery.as_ref().is_none_or(|(at, _)| r > *at));
        if refused {
            lines = lines.child(status_line(
                "triangle-alert",
                t.colors.danger,
                i18n::t(i18n::MAC_INTEGRATIONS_SIGNATURE_MISMATCH).into(),
                cx,
            ));
        }
        if s.local_only {
            lines = lines.child(status_line(
                "triangle-alert",
                t.colors.warn,
                i18n::t(i18n::MAC_INTEGRATIONS_UNREACHABLE_ADDRESS).into(),
                cx,
            ));
        }
        let again = button(
            "gh-again",
            i18n::t(i18n::MAC_INTEGRATIONS_CHECK_AGAIN),
            BtnKind::Ghost,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_github(cx)));
        div()
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_SET_UP_THE_WEBHOOK),
                None,
                cx,
            ))
            .child(card(steps, cx))
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .child(lines.flex_1().min_w_0().pt(px(5.)))
                    .child(probed(again, "gh-again")),
            )
    }

    /// How a branch, pull request or commit names an issue.
    pub(super) fn render_github_naming(&self, cx: &mut Context<Self>) -> Div {
        let key = self
            .settings
            .github
            .current()
            .and_then(|s| s.teams.iter().find(|t| t.enabled).or(s.teams.first()))
            .map_or("ENG".to_string(), |t| t.key.clone());
        let row = |title: &str, desc: String, cx: &App| {
            setting_row(title, Some(&desc), div().into_any_element(), cx).into_any_element()
        };
        div()
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_NAMING_ISSUES),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_USE_THE_ISSUE_ID_IN_ANY)),
                cx,
            ))
            .child(card(
                vec![
                    row(
                        i18n::t(i18n::MAC_INTEGRATIONS_BRANCH_NAME_OR_PULL_REQUEST_TITLE),
                        i18n::fill(
                            &i18n::fill(
                                i18n::t(i18n::MAC_INTEGRATIONS_BRANCH_EXAMPLE),
                                "lower",
                                key.to_lowercase(),
                            ),
                            "key",
                            &key,
                        ),
                        cx,
                    ),
                    row(
                        i18n::t(i18n::MAC_INTEGRATIONS_DESCRIPTION_OR_COMMIT_MESSAGE),
                        i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_FIXES_PART_OF), "key", &key),
                        cx,
                    ),
                    row(
                        i18n::t(i18n::MAC_INTEGRATIONS_PULL_REQUESTS_FROM_FORKS),
                        i18n::t(i18n::MAC_INTEGRATIONS_LINKED_BUT_THEY_MOVE_NOTHING_UNTIL)
                            .to_string(),
                        cx,
                    ),
                ],
                cx,
            ))
    }

    pub(super) fn render_github_danger(&self, cx: &mut Context<Self>) -> Div {
        let rotate = button(
            "gh-rotate",
            i18n::t(i18n::MAC_INTEGRATIONS_NEW_SECRET),
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_remote_confirm(Confirm::RotateGithubSecret, cx)
        }));
        let off = button(
            "gh-disconnect",
            i18n::t(i18n::MAC_INTEGRATIONS_DISCONNECT2),
            BtnKind::Danger,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_remote_confirm(Confirm::DisconnectGithub, cx)
        }));
        div()
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_CONNECTION),
                None,
                cx,
            ))
            .child(card(
                vec![
                    setting_row(
                        i18n::t(i18n::MAC_INTEGRATIONS_WEBHOOK_SECRET),
                        Some(i18n::t(i18n::MAC_INTEGRATIONS_REPLACE_IT_IF_IT_MAY_HAVE)),
                        probed(rotate, "gh-rotate").into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                    setting_row(
                        i18n::t(i18n::MAC_INTEGRATIONS_DISCONNECT_GITHUB),
                        Some(i18n::t(
                            i18n::MAC_INTEGRATIONS_DELIVERIES_ARE_REFUSED_LINKS_ALREADY_ON,
                        )),
                        probed(off, "gh-disconnect").into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            ))
    }
}
