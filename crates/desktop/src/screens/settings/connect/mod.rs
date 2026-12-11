//! Settings, Connect agents: make a key, then paste or click what each coding tool needs to reach
//! this server over MCP.
//!
//! Owns: `render_connect_page`.
//! Entry points: `render_connect_page`; `actions`.
//! Depends on: `data::mcp_setup`, `widgets`.
use super::*;
use crate::data::{KEY_PLACEHOLDER, McpClient, install_link, snippet};
use crate::i18n;
use gpui::Div;

mod actions;
pub(crate) use actions::name_problem;
mod state;

pub use state::{ConnectKey, ConnectSettings};

fn probed<E: ParentElement + FluentBuilder>(el: E, key: impl Into<String>) -> E {
    let key = key.into();
    el.when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
}

/// A paragraph of quiet text.
fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .text_size(t.text.small)
        .line_height(px(18.))
        .text_color(t.colors.text_meta)
        .child(text.into())
}

/// The key as the page shows it: enough to recognise, not enough to use.
fn masked(secret: &str) -> String {
    let start: String = secret.chars().take(8).collect();
    format!("{start}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}")
}

impl Tracklet {
    pub(crate) fn render_connect_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let intro = div()
            .mt(px(8.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_tertiary)
            .child(i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_INTRO));
        let body = div()
            .child(intro)
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_1_MAKE_AKEY),
                None,
                cx,
            ))
            .child(self.render_connect_key(cx))
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_2_ADD_IT_TO_YOUR_TOOL),
                None,
                cx,
            ))
            .child(self.render_connect_setup(cx))
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_3_TRY_IT),
                None,
                cx,
            ))
            .child(self.render_connect_check(cx));
        self.render_settings_frame(
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_AGENTS),
            true,
            body.into_any_element(),
            cx,
        )
    }

    /// The name of the next key: its agent's name in comments, history and delegations.
    fn render_connect_name(&self, as_me: bool, cx: &mut Context<Self>) -> AnyElement {
        let desc = if as_me {
            i18n::t(i18n::MAC_INTEGRATIONS_WHAT_THE_KEY_IS_CALLED_IN)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_NAME_HINT)
        };
        let field = &self.settings.connect_name;
        let input = text_field(
            "connect-name",
            field.focused,
            &field.input,
            None,
            None,
            FieldState::default(),
            None,
            cx,
        );
        let input = probed(input, "connect-name");
        // On a phone the field takes a line of its own under the words.
        if self.nav.phone() {
            let none = div().into_any_element();
            div()
                .child(setting_row(
                    i18n::t(i18n::MAC_INTEGRATIONS_NAME),
                    Some(desc),
                    none,
                    cx,
                ))
                .child(div().px(px(12.)).pb(px(10.)).child(input))
                .into_any_element()
        } else {
            let input = div().w(px(240.)).child(input).into_any_element();
            setting_row(i18n::t(i18n::MAC_INTEGRATIONS_NAME), Some(desc), input, cx)
                .into_any_element()
        }
    }

    /// Who the key acts as, what it may do, its name, and the button that makes it.
    fn render_connect_key(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.settings.connect;
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let (as_me, read_only, busy) = (!self.connect_as_agent(), c.read_only, c.busy);
        let acts_desc = if as_me {
            i18n::t(i18n::MAC_INTEGRATIONS_YOU_WHAT_THE_TOOL_CHANGES_APPEARS)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_AN_AGENT_OF_ITS_OWN_IN)
        };
        let acts_control = if admin {
            segmented_bar("connect-acts", cx)
                .children(
                    [
                        (false, i18n::t(i18n::MAC_INTEGRATIONS_AGENT)),
                        (true, i18n::t(i18n::MAC_INTEGRATIONS_YOU)),
                    ]
                    .map(|(me, label)| {
                        let seg = segment(("connect-acts", me as usize), label, as_me == me, cx)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.choose_connect_access(me, read_only, cx)
                            }));
                        probed(seg, format!("connect-acts-{label}"))
                    }),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };
        let raw_as_me = c.as_me;
        let read = toggle("connect-read-only", read_only, false, cx)
            .accessibility_label(i18n::t(i18n::MAC_INTEGRATIONS_READ_ONLY))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.choose_connect_access(raw_as_me, !read_only, cx)
            }));
        let make_label = match (&c.key, busy) {
            (_, true) => i18n::t(i18n::MAC_INTEGRATIONS_CREATING),
            (Some(_), false) => i18n::t(i18n::MAC_INTEGRATIONS_CREATE_ANOTHER),
            (None, false) => i18n::t(i18n::MAC_INTEGRATIONS_CREATE_KEY),
        };
        let kind = if c.key.is_some() {
            BtnKind::Secondary
        } else {
            BtnKind::Primary
        };
        let unnamed = self.connect_name(cx).is_empty();
        let make = button("connect-create", make_label, kind, busy || unnamed, cx)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.create_connect_key(cx)));
        let (title, desc) = match &c.key {
            Some(k) => (
                i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_KEY_CREATED), "name", &k.name),
                i18n::t(i18n::MAC_INTEGRATIONS_COPY_THE_SETUP_BELOW_NOW_THE),
            ),
            None => (
                i18n::t(i18n::MAC_INTEGRATIONS_KEY).into(),
                i18n::t(i18n::MAC_INTEGRATIONS_THE_TOOL_SIGNS_IN_WITH_IT),
            ),
        };
        let manage = button(
            "connect-manage",
            i18n::t(i18n::MAC_INTEGRATIONS_MANAGE_KEYS),
            BtnKind::Ghost,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.open_settings_page(SettingsPage::Tokens, window, cx)
        }));
        let controls = div()
            .flex()
            .gap(px(8.))
            .child(probed(manage, "connect-manage"))
            .child(probed(make, "connect-create"));
        // On a phone the two buttons would leave the text no room beside them.
        let key_row = if self.nav.phone() {
            let none = div().into_any_element();
            div()
                .child(setting_row(&title, Some(desc), none, cx))
                .child(controls.justify_end().px(px(12.)).pb(px(10.)))
                .into_any_element()
        } else {
            setting_row(&title, Some(desc), controls.into_any_element(), cx).into_any_element()
        };
        let rows = vec![
            setting_row(
                i18n::t(i18n::MAC_INTEGRATIONS_ACTS_AS),
                Some(acts_desc),
                acts_control,
                cx,
            )
            .into_any_element(),
            setting_row(
                i18n::t(i18n::MAC_INTEGRATIONS_READ_ONLY),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_IT_CAN_LOOK_THINGS_UP_BUT)),
                probed(read, "connect-read-only").into_any_element(),
                cx,
            )
            .into_any_element(),
            self.render_connect_name(as_me, cx),
            key_row,
        ];
        div()
            .child(card(rows, cx))
            .children(c.error.clone().map(|e| field_error(e, cx)))
    }

    /// The tool picker and what to give the one picked.
    fn render_connect_setup(&self, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let c = &self.settings.connect;
        let client = c.client;
        let url = self.connect_url();
        let shown = c.key.as_ref().map(|k| masked(&k.secret));
        let s = snippet(client, &url, shown.as_deref().unwrap_or(KEY_PLACEHOLDER));
        // Five tools are wider than a phone: there the bar takes a second line.
        let phone = self.nav.phone();
        let picker = segmented_bar("connect-client", cx)
            .when(phone, |d| d.w_full().h_auto().flex_wrap())
            .children(McpClient::ALL.map(|m| {
                let seg = segment(("connect-client", m as usize), m.label(), m == client, cx)
                    .when(phone, |d| d.h(px(ui::metrics::CONTROL_H)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.choose_connect_client(m, cx)
                    }));
                probed(seg, format!("connect-client-{}", m as usize))
            }));
        let code = div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .px(px(10.))
            .py(px(8.))
            .rounded(t.radii.md)
            .border_1()
            .border_color(t.colors.border_strong)
            .bg(t.colors.input)
            .font_family(ui::FONT_MONO)
            .text_size(t.text.small)
            .line_height(px(18.))
            .text_color(t.colors.text)
            .child(s.text);
        let link = install_link(client, &url, "").map(|_| {
            let label = i18n::fill(
                i18n::t(i18n::MAC_INTEGRATIONS_ADD_TO),
                "client",
                client.label(),
            );
            let kind = BtnKind::Primary;
            let add = button("connect-open", label, kind, c.key.is_none(), cx)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_connect_link(cx)));
            probed(add, "connect-open")
        });
        let copy = button(
            "connect-copy",
            i18n::t(i18n::MAC_INTEGRATIONS_COPY),
            BtnKind::Secondary,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_connect_setup(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().flex().child(picker))
            .child(
                div()
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_color(t.colors.text_secondary)
                    .child(s.intro),
            )
            .child(code)
            .children(s.note.map(|n| note(n, cx)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(probed(copy, "connect-copy"))
                    .children(link),
            )
    }

    /// What to ask the tool to see that it works.
    fn render_connect_check(&self, cx: &mut Context<Self>) -> Div {
        let agent = self.settings.connect.key.as_ref().filter(|k| k.agent);
        let delegate = agent.map(|k| {
            i18n::fill(
                i18n::t(i18n::MAC_INTEGRATIONS_THEN_DELEGATE),
                "name",
                &k.name,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(note(
                i18n::t(i18n::MAC_INTEGRATIONS_ASK_THE_TOOL_TO_LIST_MY),
                cx,
            ))
            .children(delegate.map(|d| note(d, cx)))
    }
}
