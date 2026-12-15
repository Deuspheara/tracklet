//! API tokens settings page with the create-token and secret dialogs. An agent token's row names
//! the agent it acts as, and an admin renames the agent from it (`agent_rename`).
//!
//! Owns: `tokens_page`, `open_token_dialog`, `token_dialog`, `token_create`, `secret_dialog`.
//! Entry points: `tokens_page`.
//! Depends on: `widgets`, `state`, `remote`.
use super::*;
use crate::i18n;
use crate::services::api_admin::ApiTokenInfo;

/// "Never", "Just now", "5m ago", or the day once it is more than a month old.
fn last_used(at: Option<i64>) -> String {
    let Some(at) = at else {
        return i18n::t(i18n::MAC_SETTINGS_NEVER).into();
    };
    if display_now_ms() - at > 30 * 86_400_000 {
        return fmt_day(at / 86_400_000);
    }
    match ago(at) {
        a if a == i18n::t(i18n::MAC_DATA_NOW) => i18n::t(i18n::MAC_SETTINGS_JUST_NOW2).into(),
        a => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_AGO), "time", a),
    }
}

/// Who a token acts as: a personal token's person, or an agent token's agent by its name now
/// (a key keeps the name it was made with, and the agent may have been renamed since).
fn acts_as(tk: &ApiTokenInfo) -> Option<&str> {
    let who = if tk.agent {
        tk.agent_name.as_deref()?
    } else {
        tk.owner.as_str()
    };
    (!who.is_empty()).then_some(who)
}

impl Tracklet {
    /// Tokens page.
    pub(crate) fn render_tokens_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let list = self.settings.tokens.clone();
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let intro = if admin {
            i18n::t(i18n::MAC_SETTINGS_PERSONAL_TOKENS_ACT_AS_APERSON)
        } else {
            i18n::t(i18n::MAC_SETTINGS_YOUR_PERSONAL_TOKENS_ADMINS_ALSO_SEE)
        };
        let toolbar = div()
            .mt(px(14.))
            .min_h(px(32.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(t.text.body)
                    .text_color(t.colors.text_tertiary)
                    .child(intro),
            )
            .child(
                button(
                    "token-new",
                    i18n::t(i18n::MAC_SETTINGS_NEW_TOKEN),
                    BtnKind::Primary,
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_token_dialog(window, cx)
                })),
            );
        let head = div()
            .mt(px(14.))
            .h(px(32.))
            .flex()
            .items_center()
            .px(px(12.))
            .child(th(i18n::t(i18n::MAC_SETTINGS_NAME), cx).flex_1())
            .child(th(i18n::t(i18n::MAC_SETTINGS_TYPE), cx).w(px(80.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_SCOPES), cx).w(px(150.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_CREATED), cx).w(px(70.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_LAST_USED), cx).w(px(80.)));
        let rows: Vec<AnyElement> = list
            .items
            .iter()
            .enumerate()
            .map(|(i, tk)| self.render_token_row(i, tk, admin, cx))
            .collect();
        let status = self.render_remote_status(&list, "tokens", SettingsPage::Tokens, cx);
        let table = if rows.is_empty() {
            let empty = (status.is_none()).then(|| {
                div()
                    .mt(px(48.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(t.text.body)
                            .text_color(t.colors.text_secondary)
                            .child(i18n::t(i18n::MAC_SETTINGS_NO_TOKENS_YET)),
                    )
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(i18n::t(i18n::MAC_SETTINGS_CREATE_ONE_TO_USE_THE_REST)),
                    )
            });
            div().children(empty)
        } else {
            div().flex().flex_col().child(head).children(rows)
        };
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_API_TOKENS),
            false,
            div()
                .child(toolbar)
                .child(table)
                .children(status)
                .into_any_element(),
            cx,
        )
    }

    /// One token: name and who it acts as, type, scopes, dates, and the rename (agents, for
    /// admins) and revoke buttons.
    fn render_token_row(
        &self,
        i: usize,
        tk: &ApiTokenInfo,
        admin: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let group: SharedString = format!("trow-{i}").into();
        let cell = |w: f32, text: String| {
            div()
                .w(px(w))
                .flex_none()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .pr(px(8.))
                .text_size(t.text.small)
                .text_color(t.colors.text_secondary)
                .child(text)
        };
        let confirm = Confirm::RevokeToken {
            id: tk.id,
            name: tk.name.clone(),
            agent: tk.agent,
        };
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_weight(FontWeight(500.))
                    .child(tk.name.clone()),
            )
            .children(acts_as(tk).map(|who| {
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::fill(i18n::t(i18n::MAC_SETTINGS_ACTS_AS), "name", who))
            }));
        let renamed = tk.clone();
        let rename = (admin && tk.agent_id.is_some()).then(|| {
            div()
                .id(("agent-rename", i))
                .pressable(i18n::t(i18n::MAC_SETTINGS_RENAME_AGENT))
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .opacity(0.)
                .group_hover(group.clone(), |s| s.opacity(1.))
                .hover_bg(t.colors.control_active, t.radii.pill)
                .focusable()
                .focus_visible(|s| s.border_1().border_color(t.colors.border_focus).opacity(1.))
                .tooltip_with_shortcut(i18n::t(i18n::MAC_SETTINGS_RENAME_AGENT), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_agent_rename(&renamed, window, cx)
                }))
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("agent-rename-{i}")))
                })
                .child(icon("pencil", 14., t.colors.text_secondary))
        });
        let name = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .pr(px(8.))
            .child(words)
            .children(rename);
        let revoke = div()
            .id(("token-revoke", i))
            .pressable(i18n::t(i18n::MAC_SETTINGS_REVOKE_TOKEN))
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .opacity(0.)
            .group_hover(group.clone(), |s| s.opacity(1.))
            .hover_bg(t.colors.control_active, t.radii.pill)
            .focusable()
            .focus_visible(|s| s.border_1().border_color(t.colors.border_focus).opacity(1.))
            .tooltip_with_shortcut(i18n::t(i18n::MAC_SETTINGS_REVOKE_TOKEN), None)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_remote_confirm(confirm.clone(), cx)
            }))
            .child(icon("trash-2", 14., t.colors.text_secondary));
        table_row(("token-row", i), 44., cx)
            .group(group)
            .relative()
            .px(px(12.))
            .child(name)
            .child(cell(
                80.,
                if tk.agent {
                    i18n::t(i18n::MAC_SETTINGS_AGENT)
                } else {
                    i18n::t(i18n::MAC_SETTINGS_PERSONAL)
                }
                .into(),
            ))
            .child(cell(150., tk.scopes.clone()))
            .child(cell(70., fmt_day(tk.created_at / 86_400_000)))
            .child(cell(80., last_used(tk.last_used_at)))
            .child(div().absolute().right(px(-32.)).top(px(10.)).child(revoke))
            .into_any_element()
    }

    /// Open token dialog.
    pub fn open_token_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings
            .token_name
            .input
            .update(cx, |i, cx| i.set_text("", cx));
        self.settings.error = None;
        self.settings.dialog = Some(Dialog::Token {
            agent: false,
            scopes: [true, true, true],
        });
        focus_input(&self.settings.token_name.input.clone(), window, cx);
        cx.notify();
    }

    /// Token dialog.
    pub(crate) fn render_token_dialog(
        &mut self,
        agent: bool,
        scopes: [bool; 3],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let err = self.settings.error.clone();
        let kind_seg = segmented_bar("seg-token-kind", cx).children(
            [
                (false, i18n::t(i18n::MAC_SETTINGS_PERSONAL_TOKEN)),
                (true, i18n::t(i18n::MAC_SETTINGS_AGENT)),
            ]
            .map(|(a, label)| {
                segment(("token-kind", a as usize), label, agent == a, cx).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.settings.dialog = Some(Dialog::Token { agent: a, scopes });
                        cx.notify();
                    },
                ))
            }),
        );
        let names = ["read", "write", "comment"];
        let scope_rows = names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                div()
                    .id(("scope-row", i))
                    .pressable_toggled(*n, scopes[i])
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .hover_bg(t.colors.popover_hover, t.radii.md)
                    .text_size(t.text.body)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let mut s = scopes;
                        s[i] = !s[i];
                        this.settings.dialog = Some(Dialog::Token { agent, scopes: s });
                        cx.notify();
                    }))
                    .child(
                        check_box(("scope-box", i), scopes[i], cx)
                            .accessibility_label(*n)
                            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                                // The row toggles on a click of its own: do it once.
                                cx.stop_propagation();
                                let mut s = scopes;
                                s[i] = !s[i];
                                this.settings.dialog = Some(Dialog::Token { agent, scopes: s });
                                cx.notify();
                            })),
                    )
                    .child(*n)
            })
            .collect::<Vec<_>>();
        let empty = self
            .settings
            .token_name
            .input
            .read(cx)
            .text()
            .trim()
            .is_empty()
            || !scopes.iter().any(|s| *s);
        dialog_card(
            440.,
            i18n::t(i18n::MAC_SETTINGS_NEW_API_TOKEN),
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(label_text(i18n::t(i18n::MAC_SETTINGS_NAME), cx))
                .child(text_field(
                    "token-name",
                    self.settings.token_name.focused,
                    &self.settings.token_name.input,
                    None,
                    None,
                    FieldState {
                        error: err.is_some(),
                        disabled: false,
                    },
                    None,
                    cx,
                ))
                .children(err.map(|e| field_error(e, cx)))
                .child(
                    div()
                        .mt(px(16.))
                        .child(label_text(i18n::t(i18n::MAC_SETTINGS_TYPE), cx)),
                )
                .child(kind_seg)
                .child(
                    div()
                        .mt(px(16.))
                        .child(label_text(i18n::t(i18n::MAC_SETTINGS_SCOPES), cx)),
                )
                .children(scope_rows)
                .child(self.render_dialog_footer(
                    None,
                    i18n::t(i18n::MAC_SETTINGS_CREATE_TOKEN),
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }

    /// Token create.
    pub(crate) fn token_create(&mut self, agent: bool, scopes: [bool; 3], cx: &mut Context<Self>) {
        let name = self
            .settings
            .token_name
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        if name.is_empty() {
            return;
        }
        let scope_text = ["read", "write", "comment"]
            .iter()
            .zip(scopes)
            .filter(|(_, on)| *on)
            .map(|(n, _)| *n)
            .collect::<Vec<_>>()
            .join(" ");
        self.settings.busy = true;
        self.settings.error = None;
        let api = self.settings_api();
        let fut = if agent {
            futures::future::Either::Left(api.create_agent(
                name.clone(),
                scope_text.clone(),
                self.settings_team_ids(),
            ))
        } else {
            futures::future::Either::Right(api.create_token(name.clone(), scope_text.clone()))
        };
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.busy = false;
                match res {
                    Ok(tok) => {
                        t.load_tokens(cx);
                        t.settings.dialog = Some(Dialog::Secret {
                            name,
                            token: tok.token,
                        });
                    }
                    Err(e) => t.settings.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Secret dialog.
    pub(crate) fn render_secret_dialog(
        &mut self,
        name: String,
        token: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let tok = token.clone();
        dialog_card(
            480.,
            i18n::t(i18n::MAC_SETTINGS_COPY_YOUR_TOKEN),
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .text_size(t.text.body)
                        .text_color(t.colors.text_secondary)
                        .line_height(px(20.))
                        .child(i18n::fill(
                            i18n::t(i18n::MAC_SETTINGS_TOKEN_CREATED),
                            "name",
                            &name,
                        )),
                )
                .child(
                    div()
                        .mt(px(12.))
                        .p(px(10.))
                        .rounded(t.radii.md)
                        .border_1()
                        .border_color(t.colors.border_strong)
                        .bg(t.colors.input)
                        .text_size(t.text.small)
                        .text_color(t.colors.text)
                        .overflow_hidden()
                        .child(token),
                )
                .child(
                    div()
                        .mt(px(16.))
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            button(
                                "secret-copy",
                                i18n::t(i18n::MAC_SETTINGS_COPY),
                                BtnKind::Secondary,
                                false,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        tok.clone(),
                                    ));
                                    this.settings_toast(i18n::t(i18n::MAC_SETTINGS_TOKEN_COPIED));
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            button(
                                "secret-done",
                                i18n::t(i18n::MAC_SETTINGS_DONE),
                                BtnKind::Primary,
                                false,
                                cx,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| this.close_settings_dialog(cx),
                            )),
                        ),
                ),
        )
        .into_any_element()
    }
}
