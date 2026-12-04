//! Settings, Connect agents: make a key, then paste or click what each coding tool needs to reach
//! this server over MCP.
//!
//! Owns: `render_connect_page`.
//! Entry points: `render_connect_page`; `actions`.
//! Depends on: `data::mcp_setup`, `widgets`.
use super::*;
use crate::data::{KEY_PLACEHOLDER, McpClient, install_link, snippet};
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
            .child(
                "Let Claude Code, Codex, Cursor and other tools find, create and update issues \
                 here over MCP. There is nothing to install.",
            );
        let body = div()
            .child(intro)
            .child(section_head("1. Make a key", None, cx))
            .child(self.render_connect_key(cx))
            .child(section_head("2. Add it to your tool", None, cx))
            .child(self.render_connect_setup(cx))
            .child(section_head("3. Try it", None, cx))
            .child(self.render_connect_check(cx));
        self.render_settings_frame("Connect agents", true, body.into_any_element(), cx)
    }

    /// The name of the next key: its agent's name in comments, history and delegations.
    fn render_connect_name(&self, as_me: bool, cx: &mut Context<Self>) -> AnyElement {
        let desc = if as_me {
            "What the key is called in your list of keys."
        } else {
            "How it shows in comments, history and when you delegate. You can rename it later \
             under API tokens."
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
                .child(setting_row("Name", Some(desc), none, cx))
                .child(div().px(px(12.)).pb(px(10.)).child(input))
                .into_any_element()
        } else {
            let input = div().w(px(240.)).child(input).into_any_element();
            setting_row("Name", Some(desc), input, cx).into_any_element()
        }
    }

    /// Who the key acts as, what it may do, its name, and the button that makes it.
    fn render_connect_key(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.settings.connect;
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let (as_me, read_only, busy) = (!self.connect_as_agent(), c.read_only, c.busy);
        let acts_desc = if as_me {
            "You: what the tool changes appears under your name."
        } else {
            "An agent of its own, in every team you see. You can delegate issues to it."
        };
        let acts_control = if admin {
            segmented_bar("connect-acts", cx)
                .children([(false, "Agent"), (true, "You")].map(|(me, label)| {
                    let seg = segment(("connect-acts", me as usize), label, as_me == me, cx)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.choose_connect_access(me, read_only, cx)
                        }));
                    probed(seg, format!("connect-acts-{label}"))
                }))
                .into_any_element()
        } else {
            div().into_any_element()
        };
        let raw_as_me = c.as_me;
        let read = toggle("connect-read-only", read_only, false, cx)
            .accessibility_label("Read only")
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.choose_connect_access(raw_as_me, !read_only, cx)
            }));
        let make_label = match (&c.key, busy) {
            (_, true) => "Creating\u{2026}",
            (Some(_), false) => "Create another",
            (None, false) => "Create key",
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
                format!("Key \u{201c}{}\u{201d} created", k.name),
                "Copy the setup below now: the key is not shown again once you leave.",
            ),
            None => (
                "Key".into(),
                "The tool signs in with it. It is filled into the setup below.",
            ),
        };
        let manage = button("connect-manage", "Manage keys", BtnKind::Ghost, false, cx).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_settings_page(SettingsPage::Tokens, window, cx)
            }),
        );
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
            setting_row("Acts as", Some(acts_desc), acts_control, cx).into_any_element(),
            setting_row(
                "Read only",
                Some("It can look things up but change nothing."),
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
            let label = format!("Add to {}", client.label());
            let kind = BtnKind::Primary;
            let add = button("connect-open", label, kind, c.key.is_none(), cx)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_connect_link(cx)));
            probed(add, "connect-open")
        });
        let copy = button("connect-copy", "Copy", BtnKind::Secondary, false, cx)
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
            format!(
                "Then delegate an issue to \u{201c}{}\u{201d} and ask it for its delegated \
                 issues.",
                k.name
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(note(
                "Ask the tool to \u{201c}list my Tracklet teams\u{201d}.",
                cx,
            ))
            .children(delegate.map(|d| note(d, cx)))
    }
}
