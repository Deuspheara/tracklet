//! Help sheet rendering: keycaps, chord rows, help links and the overlay itself.
//! Owns: `cap`, `chord_view`, `render_help_link`, `server_page`, `render_help_sheet`.
//! Depends on: `state`, `rows_from_keymap`.
use super::*;
use crate::i18n;

/// The repository's documentation, readable without a server.
const DOCS_URL: &str = "https://github.com/Deuspheara/tracklet/tree/main/docs";

// ------------------------------------------------------------------------------------ view
/// One keycap.
pub(super) fn cap(label: String, cx: &App) -> AnyElement {
    let t = theme(cx);
    div()
        .h(px(18.))
        .min_w(px(18.))
        .px(px(5.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .bg(t.colors.control)
        .border_1()
        .border_color(t.colors.border_subtle)
        .text_size(t.text.kbd)
        .text_color(t.colors.text_secondary)
        .child(label)
        .into_any_element()
}

fn chord_view(chord: &[Vec<String>], cx: &App) -> AnyElement {
    let t = theme(cx);
    let mut row = div().flex().items_center().gap(px(4.));
    for (i, stroke) in chord.iter().enumerate() {
        if i > 0 {
            row = row.child(
                div()
                    .text_size(t.text.kbd)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_PAGES_THEN)),
            );
        }
        for k in stroke {
            row = row.child(cap(k.clone(), cx));
        }
    }
    row.into_any_element()
}

impl Tracklet {
    fn render_help_link(
        &self,
        id: &'static str,
        ic: &'static str,
        label: &'static str,
        trail: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(label)
            .h(px(40.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(t.radii.md)
            .border_1()
            .border_color(t.colors.border_strong)
            .bg(t.colors.control)
            .cursor_pointer()
            .text_size(t.text.body)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text)
            .hover_bg(t.colors.control_active, t.radii.md)
            .child(icon(ic, 14., t.colors.accent))
            .child(div().flex_1().child(label))
            .children(trail.map(|n| icon(n, 14., t.colors.text_tertiary)))
    }

    /// A public page of the server this app syncs with (`/support`, `/privacy`, `/terms`).
    pub(crate) fn server_page(&self, page: &str) -> String {
        let base = &self.sync.config().base_url;
        format!("{}/{page}", base.trim_end_matches('/'))
    }

    /// The side sheet plus its scrim, or `None` while closed.
    /// The help sheet, or its exit (slide + fade over `EXIT_BASE`) right after it closed.
    pub(crate) fn render_help_sheet(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        shared::presence::remember("help", self.help.open.then_some(&true));
        if self.help.open {
            return self.render_help_sheet_live(cx);
        }
        self.render_ghost(
            "help",
            ui::motion::EXIT_BASE,
            cx,
            |this, open: bool| this.help.open = open,
            |this| std::mem::replace(&mut this.help.open, false),
            |this, cx| this.render_help_sheet_live(cx),
        )
    }

    fn render_help_sheet_live(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.help.open {
            return None;
        }
        let t = theme(cx);
        let page = self.help.page;
        let q = self.help.input.read(cx).text().trim().to_string();
        let all = live_shortcuts();

        let header = div()
            .h(px(60.))
            .flex_none()
            .pl(px(if page == HelpPage::Shortcuts {
                10.
            } else {
                16.
            }))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .when(page == HelpPage::Shortcuts, |d| {
                d.child(
                    div()
                        .id("help-back")
                        .pressable(i18n::t(i18n::MAC_HELP_BACK))
                        .size(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .hover_bg(t.colors.row_hover, t.radii.pill)
                        .tooltip_with_shortcut(i18n::t(i18n::MAC_HELP_BACK), None)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_help(HelpPage::Help, window, cx)
                        }))
                        .child(icon("chevron-left", 16., t.colors.text_secondary)),
                )
            })
            .child(
                div()
                    .flex_1()
                    .text_size(px(16.))
                    .font_weight(FontWeight(600.))
                    .text_color(t.colors.text)
                    .child(if page == HelpPage::Help {
                        i18n::t(i18n::MAC_HELP_TITLE)
                    } else {
                        i18n::t(i18n::MAC_HELP_KEYBOARD_SHORTCUTS)
                    }),
            )
            .child(
                div()
                    .id("help-close")
                    .pressable(i18n::t(i18n::MAC_HELP_CLOSE))
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .tooltip_with_shortcut(i18n::t(i18n::MAC_HELP_CLOSE), Some("Esc"))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.close_help(window, cx)),
                    )
                    .child(icon("x", 16., t.colors.text_secondary)),
            );

        let search = div()
            .mx(px(16.))
            .h(px(44.))
            .flex_none()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(t.colors.border_strong)
            .bg(t.colors.input)
            .text_size(t.text.small)
            .text_color(t.colors.text)
            .child(icon("search", 14., t.colors.text_secondary))
            .child(div().flex_1().min_w_0().child(self.help.input.clone()));

        let mut body = div()
            .id("help-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(16.))
            .pb(px(16.))
            .flex()
            .flex_col();
        if page == HelpPage::Help && q.is_empty() {
            body = body
                .pt(px(16.))
                .gap(px(18.))
                .child(
                    self.render_help_link(
                        "help-docs",
                        "file-text",
                        i18n::t(i18n::MAC_HELP_DOCS),
                        Some("external-link"),
                        cx,
                    )
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.open_url(DOCS_URL))),
                )
                .child(
                    self.render_help_link(
                        "help-support",
                        "circle-help",
                        i18n::t(i18n::MAC_HELP_SUPPORT),
                        Some("external-link"),
                        cx,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.open_url(&this.server_page("support"))
                    })),
                )
                .child(
                    self.render_help_link(
                        "help-privacy",
                        "eye",
                        i18n::t(i18n::MAC_HELP_PRIVACY),
                        Some("external-link"),
                        cx,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.open_url(&this.server_page("privacy"))
                    })),
                )
                .child(
                    self.render_help_link(
                        "help-terms",
                        "file-text",
                        i18n::t(i18n::MAC_HELP_TERMS),
                        Some("external-link"),
                        cx,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.open_url(&this.server_page("terms"))
                    })),
                )
                .child(
                    self.render_help_link(
                        "help-keys",
                        "keyboard",
                        i18n::t(i18n::MAC_HELP_KEYBOARD_SHORTCUTS),
                        None,
                        cx,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.open_help(HelpPage::Shortcuts, window, cx)
                        },
                    )),
                )
                .child(
                    self.render_help_link(
                        "help-settings",
                        "settings",
                        i18n::t(i18n::MAC_HELP_SETTINGS),
                        Some("chevron-right"),
                        cx,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.close_help(window, cx);
                            this.open_settings_page(SettingsPage::Preferences, window, cx)
                        },
                    )),
                );
        } else {
            let mut any = false;
            let mut first = true;
            for g in GROUPS.iter().chain(["Other"].iter()) {
                let rows: Vec<&Shortcut> = all
                    .iter()
                    .filter(|s| s.group == *g && matches(s, &q))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                any = true;
                let mt = if first { 15. } else { 18. };
                first = false;
                body = body
                    .child(
                        div()
                            .h(px(32.))
                            .flex_none()
                            .mt(px(mt))
                            .flex()
                            .items_center()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(group_title(g)),
                    )
                    .children(rows.into_iter().map(|s| {
                        div()
                            .h(px(33.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.text.body)
                                    .text_color(t.colors.text_secondary)
                                    .child(s.label.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .gap(px(8.))
                                    .children(s.keys.iter().enumerate().map(|(i, c)| {
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .when(i > 0, |d| {
                                                d.child(
                                                    div()
                                                        .text_size(t.text.kbd)
                                                        .text_color(t.colors.text_tertiary)
                                                        .child(i18n::t(i18n::MAC_HELP_OR)),
                                                )
                                            })
                                            .child(chord_view(c, cx))
                                    })),
                            )
                    }));
            }
            if !any {
                body = body.child(
                    div()
                        .pt(px(40.))
                        .flex()
                        .justify_center()
                        .text_size(t.text.body)
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::fill(i18n::t(i18n::MAC_HELP_NO_MATCH), "query", &q)),
                );
            }
        }

        let panel = enter(
            div()
                .absolute()
                .top(px(12.))
                .bottom(px(12.))
                .right(px(15.))
                .w(px(PANEL_W))
                .flex()
                .flex_col()
                .rounded(t.radii.xl)
                .bg(t.colors.popover)
                .border_1()
                .border_color(t.colors.border_strong)
                .shadow_sm()
                .overflow_hidden()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(header)
                .child(search)
                .child(body.with_scrollbar()),
            "help-panel-in",
            ui::motion::SLOW,
            |el, d| el.opacity(d).right(px(15. - 12. * (1. - d))),
        );
        Some(
            deferred(shared::presence::exit_fade(
                div()
                    .id("help-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.close_help(window, cx)),
                    )
                    .child(scrim(t.colors.overlay, "help-scrim"))
                    .child(panel),
                "help-exit",
            ))
            .with_priority(20)
            .into_any_element(),
        )
    }
}
