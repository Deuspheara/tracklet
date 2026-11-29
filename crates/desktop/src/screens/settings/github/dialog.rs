//! The dialog that shows a new webhook's address and secret, once.
//!
//! Owns: `render_github_secret_dialog`.
//! Entry points: called by the settings dialog dispatch.
//! Depends on: `services::api_github`.
use super::super::*;
use super::probed;
use crate::services::api_github::GithubWebhook;
use gpui::Div;

impl Tracklet {
    /// A labelled value with its copy button.
    fn render_github_value(
        &self,
        label: &'static str,
        key: &'static str,
        value: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        let copied = value.clone();
        let copy = button(key, "Copy", BtnKind::Secondary, false, cx).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()));
                this.settings_toast(format!("{label} copied"));
                cx.notify();
            },
        ));
        div().mt(px(12.)).child(label_text(label, cx)).child(
            div()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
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
                        .child(value),
                )
                .child(probed(copy, key)),
        )
    }

    pub(crate) fn render_github_secret_dialog(
        &mut self,
        webhook: GithubWebhook,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let done = button("gh-secret-done", "Done", BtnKind::Primary, false, cx)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_settings_dialog(cx)));
        let close = self.render_dialog_close_button(cx);
        let address = self.render_github_value("Payload URL", "gh-secret-url", webhook.url, cx);
        let secret = self.render_github_value("Secret", "gh-secret-copy", webhook.secret, cx);
        dialog_card(520., "Add the webhook in GitHub", close, cx)
            .child(
                div()
                    .p(px(20.))
                    .child(
                        div()
                            .text_size(t.text.body)
                            .line_height(px(20.))
                            .text_color(t.colors.text_secondary)
                            .child(
                                "Paste both into the new webhook. This is the only time the \
                                 secret is shown.",
                            ),
                    )
                    .child(address)
                    .child(secret)
                    .child(
                        div()
                            .mt(px(16.))
                            .flex()
                            .justify_end()
                            .child(probed(done, "gh-secret-done")),
                    ),
            )
            .into_any_element()
    }
}
