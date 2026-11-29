//! The parts of the GitHub page about the connection itself: what is missing, connecting, the
//! steps to follow in GitHub with the latest delivery, how issues are named, and removing it.
//!
//! Owns: `render_github_{unconfigured,connect,setup,naming,danger}`.
//! Entry points: called by `render_github_page`.
//! Depends on: `services::api_github`, `widgets`.
use super::super::*;
use super::probed;
use crate::data::ago;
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
        let again = button("gh-again", "Check again", BtnKind::Secondary, false, cx)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_github(cx)));
        div()
            .child(section_head(
                "Server setup needed",
                Some("The server has no key to make webhook secrets with."),
                cx,
            ))
            .child(card(
                vec![
                    div()
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(note(
                            "Whoever runs the server adds this setting, with at least 32 \
                             random characters, and restarts it:",
                            cx,
                        ))
                        .child(code("SECRET_KEY=<output of: openssl rand -hex 32>", cx))
                        .child(note("The steps are in deploy/README.md, under GitHub.", cx))
                        .into_any_element(),
                ],
                cx,
            ))
            .child(div().mt(px(12.)).flex().child(probed(again, "gh-again")))
    }

    pub(super) fn render_github_connect(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.settings.busy;
        let label = if busy {
            "Connecting\u{2026}"
        } else {
            "Connect GitHub"
        };
        let connect = button("gh-connect", label, BtnKind::Primary, busy, cx).on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| this.create_github_secret(false, cx)),
        );
        div().mt(px(24.)).child(card(
            vec![
                setting_row(
                    "Connect a repository",
                    Some(
                        "Creates a webhook address and a secret for this workspace. Tracklet \
                         only receives: it gets no access to your GitHub account.",
                    ),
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
        let copy = button("gh-copy-url", "Copy", BtnKind::Secondary, false, cx).on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()));
                this.settings_toast("Webhook URL copied");
                cx.notify();
            }),
        );
        let address = div()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(code(url, cx).flex_1())
            .child(probed(copy, "gh-copy-url"));
        let steps = vec![
            step(
                1,
                "In GitHub, open the repository (or organization), then Settings, Webhooks, \
                 Add webhook.",
                None,
                cx,
            ),
            step(2, "Payload URL", Some(address.into_any_element()), cx),
            step(
                3,
                "Content type",
                Some(code("application/json", cx).into_any_element()),
                cx,
            ),
            step(
                4,
                "Secret: paste the one shown when you connected. Lost it? Make a new one below.",
                None,
                cx,
            ),
            step(
                5,
                "Choose \u{201c}Let me select individual events\u{201d} and tick Pull requests \
                 and Pushes only. Keep SSL verification on, then Add webhook.",
                None,
                cx,
            ),
        ];
        let mut lines = div().flex().flex_col().gap(px(6.));
        lines = lines.child(match &s.last_delivery {
            Some((at, what)) => {
                let when = match ago(*at).as_str() {
                    "now" => "just now".to_string(),
                    a => format!("{a} ago"),
                };
                status_line(
                    "circle-check",
                    t.colors.ok,
                    format!("Last delivery {when}: {what}"),
                    cx,
                )
            }
            None => status_line(
                "circle-dashed",
                t.colors.text_tertiary,
                "No delivery yet. GitHub sends a ping as soon as the webhook is added.".into(),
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
                "A delivery was refused because its signature did not match. Check the secret \
                 in GitHub."
                    .into(),
                cx,
            ));
        }
        if s.local_only {
            lines = lines.child(status_line(
                "triangle-alert",
                t.colors.warn,
                "GitHub cannot reach this address. Whoever runs the server sets \
                 WEBHOOK_PUBLIC_URL to a public HTTPS address of its webhook listener: see \
                 deploy/README.md, under GitHub."
                    .into(),
                cx,
            ));
        }
        let again = button("gh-again", "Check again", BtnKind::Ghost, false, cx)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_github(cx)));
        div()
            .child(section_head("Set up the webhook", None, cx))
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
                "Naming issues",
                Some("Use the issue ID in any of these places."),
                cx,
            ))
            .child(card(
                vec![
                    row(
                        "Branch name or pull request title",
                        format!(
                            "ada/{}-12-fix-login, or \u{201c}{key}-12: fix login\u{201d}",
                            key.to_lowercase()
                        ),
                        cx,
                    ),
                    row(
                        "Description or commit message",
                        format!(
                            "\u{201c}Fixes {key}-12\u{201d} completes it on merge; \
                             \u{201c}Part of {key}-12\u{201d} only links it"
                        ),
                        cx,
                    ),
                    row(
                        "Pull requests from forks",
                        "Linked, but they move nothing until they are merged".to_string(),
                        cx,
                    ),
                ],
                cx,
            ))
    }

    pub(super) fn render_github_danger(&self, cx: &mut Context<Self>) -> Div {
        let rotate = button(
            "gh-rotate",
            "New secret\u{2026}",
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_remote_confirm(Confirm::RotateGithubSecret, cx)
        }));
        let off = button(
            "gh-disconnect",
            "Disconnect\u{2026}",
            BtnKind::Danger,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_remote_confirm(Confirm::DisconnectGithub, cx)
        }));
        div()
            .child(section_head("Connection", None, cx))
            .child(card(
                vec![
                    setting_row(
                        "Webhook secret",
                        Some("Replace it if it may have leaked, or if you lost it"),
                        probed(rotate, "gh-rotate").into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                    setting_row(
                        "Disconnect GitHub",
                        Some("Deliveries are refused. Links already on issues stay"),
                        probed(off, "gh-disconnect").into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            ))
    }
}
