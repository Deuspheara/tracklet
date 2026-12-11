//! The webhook dialogs: the address and events of one, and the signing secret, shown once.
//!
//! Owns: `render_webhook_dialog`, `render_webhook_secret_dialog`.
//! Entry points: called by the settings dialog dispatch.
use super::super::*;
use super::probed;
use crate::i18n;
use crate::services::api_webhooks::{WEBHOOK_EVENTS, WebhookSecret};

impl Tracklet {
    pub(crate) fn render_webhook_dialog(
        &mut self,
        id: Option<Uuid>,
        events: [bool; 3],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let error = self.settings.error.clone();
        let focused = self.settings.webhook_url.focused;
        let state = FieldState {
            error: error.is_some(),
            disabled: false,
        };
        let boxes: Vec<AnyElement> = WEBHOOK_EVENTS
            .iter()
            .enumerate()
            .map(|(i, (name, label))| {
                let on = events[i];
                let key = format!("hook-event-{name}");
                div()
                    .id(SharedString::from(key.clone()))
                    .pressable_selected(i18n::t(*label), on)
                    .relative()
                    .h(px(28.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(t.radii.md)
                    .cursor_pointer()
                    .hover_bg(t.colors.popover_hover, t.radii.md)
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .child(picker_checkbox(on, cx))
                    .child(i18n::t(*label))
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let mut next = events;
                        next[i] = !on;
                        this.settings.dialog = Some(Dialog::Webhook { id, events: next });
                        this.settings.error = None;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let (title, primary) = match id {
            Some(_) => (
                i18n::t(i18n::MAC_INTEGRATIONS_EDIT_WEBHOOK),
                i18n::t(i18n::MAC_INTEGRATIONS_SAVE),
            ),
            None => (
                i18n::t(i18n::MAC_INTEGRATIONS_NEW_WEBHOOK),
                i18n::t(i18n::MAC_INTEGRATIONS_ADD_WEBHOOK),
            ),
        };
        let close = self.render_dialog_close_button(cx);
        dialog_card(520., title, close, cx)
            .child(
                div()
                    .p(px(20.))
                    .pt(px(8.))
                    .child(label_text(i18n::t(i18n::MAC_INTEGRATIONS_ADDRESS), cx))
                    .child(text_field(
                        "hook-field-url",
                        focused,
                        &self.settings.webhook_url.input,
                        None,
                        None,
                        state,
                        None,
                        cx,
                    ))
                    .child(
                        div()
                            .mt(px(16.))
                            .child(label_text(i18n::t(i18n::MAC_INTEGRATIONS_SEND), cx)),
                    )
                    .child(div().flex().gap(px(16.)).children(boxes))
                    .children(error.map(|e| field_error(e, cx)))
                    .child(self.render_dialog_footer(None, primary, BtnKind::Primary, false, cx)),
            )
            .into_any_element()
    }

    pub(crate) fn render_webhook_secret_dialog(
        &mut self,
        secret: WebhookSecret,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let done = button(
            "hook-secret-done",
            i18n::t(i18n::MAC_INTEGRATIONS_DONE),
            BtnKind::Primary,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_settings_dialog(cx)));
        let copied = secret.0.clone();
        let copy = button(
            "hook-secret-copy",
            i18n::t(i18n::MAC_INTEGRATIONS_COPY),
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()));
            this.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_SECRET_COPIED));
            cx.notify();
        }));
        let close = self.render_dialog_close_button(cx);
        dialog_card(
            520.,
            i18n::t(i18n::MAC_INTEGRATIONS_SIGNING_SECRET),
            close,
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .text_size(t.text.body)
                        .line_height(px(20.))
                        .text_color(t.colors.text_secondary)
                        .child(i18n::t(i18n::MAC_INTEGRATIONS_SIGNATURE_HEADER)),
                )
                .child(
                    div()
                        .mt(px(12.))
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
                                .child(secret.0),
                        )
                        .child(probed(copy, "hook-secret-copy")),
                )
                .child(
                    div()
                        .mt(px(16.))
                        .flex()
                        .justify_end()
                        .child(probed(done, "hook-secret-done")),
                ),
        )
        .into_any_element()
    }
}
