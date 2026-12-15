//! Create/edit label dialog, colour grid and merge dialog.
//!
//! Owns: `open_label_dialog`, `color_grid`, `label_dialog`, `merge_dialog`.
//! Entry points: `open_label_dialog`.
//! Depends on: `dialogs` of settings.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Open label dialog.
    pub fn open_label_dialog(
        &mut self,
        id: Option<Uuid>,
        prefill: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (name, color) = match id.and_then(|i| self.lookup.labels.get(&i)) {
            Some(l) => (l.name.clone(), hex_of(l.color)),
            None => (
                prefill.unwrap_or_default().to_string(),
                hex_string(COLOR_CHOICES[(self.lookup.labels.len() + 5) % COLOR_CHOICES.len()]),
            ),
        };
        self.settings
            .name
            .input
            .update(cx, |i, cx| i.set_text(&name, cx));
        self.settings.error = None;
        self.settings.menu = None;
        self.settings.dialog = Some(Dialog::Label { id, color });
        focus_input(&self.settings.name.input.clone(), window, cx);
        cx.notify();
    }

    /// Color grid.
    pub(crate) fn render_color_grid(
        &self,
        current: &str,
        pick: impl Fn(&mut Tracklet, String, &mut Context<Tracklet>) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(COLOR_CHOICES.iter().enumerate().map(|(i, c)| {
                let hex = hex_string(*c);
                let sel = hex.eq_ignore_ascii_case(current);
                let pick = pick.clone();
                swatch(("swatch", i), parse_hex(&hex), sel, cx).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| pick(this, hex.clone(), cx)),
                )
            }))
    }

    /// Label dialog.
    pub(crate) fn render_label_dialog(
        &mut self,
        id: Option<Uuid>,
        color: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let err = self.settings.error.clone();
        let grid = self.render_color_grid(
            &color,
            move |this, hex, cx| {
                this.settings.dialog = Some(Dialog::Label { id, color: hex });
                cx.notify();
            },
            cx,
        );
        let empty = self.settings.name.input.read(cx).text().trim().is_empty();
        dialog_card(
            440.,
            if id.is_some() {
                i18n::t(i18n::MAC_SETTINGS_EDIT_LABEL)
            } else {
                i18n::t(i18n::MAC_SETTINGS_NEW_LABEL)
            },
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .mb(px(8.))
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .child(i18n::t(i18n::MAC_SETTINGS_NAME)),
                )
                .child(text_field(
                    "label-name",
                    self.settings.name.focused,
                    &self.settings.name.input,
                    None,
                    Some(
                        div()
                            .size(px(8.))
                            .flex_none()
                            .rounded_full()
                            .bg(parse_hex(&color))
                            .into_any_element(),
                    ),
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
                        .mt(px(6.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::t(i18n::MAC_SETTINGS_USE_GROUP_NAME_TO_NEST_A)),
                )
                .child(
                    div()
                        .mt(px(16.))
                        .mb(px(8.))
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .child(i18n::t(i18n::MAC_SETTINGS_COLOUR)),
                )
                .child(grid)
                .child(self.render_dialog_footer(
                    None,
                    if id.is_some() {
                        i18n::t(i18n::MAC_SETTINGS_SAVE)
                    } else {
                        i18n::t(i18n::MAC_SETTINGS_CREATE_LABEL)
                    },
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }

    /// Merge dialog.
    pub(crate) fn render_merge_dialog(
        &mut self,
        from: Uuid,
        to: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let mut others: Vec<&LabelInfo> = l.labels.values().filter(|x| x.id != from).collect();
        others.sort_by_key(|x| x.name.to_lowercase());
        let src = l
            .labels
            .get(&from)
            .map_or(String::new(), |x| x.name.clone());
        dialog_card(
            440.,
            i18n::t(i18n::MAC_SETTINGS_MERGE_LABEL),
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .mb(px(12.))
                        .text_size(t.text.body)
                        .text_color(t.colors.text_secondary)
                        .child(i18n::fill(
                            i18n::t(i18n::MAC_SETTINGS_MERGE_HELP),
                            "name",
                            &src,
                        )),
                )
                .child(
                    div()
                        .id("merge-list")
                        .max_h(px(220.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .children(others.into_iter().map(|o| {
                            let oid = o.id;
                            let sel = to == Some(oid);
                            menu_item(eid("merge-opt", oid), "", false, cx)
                                .pressable_selected(o.name.clone(), sel)
                                .when(sel, |d| d.bg(t.colors.popover_hover))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.settings.dialog = Some(Dialog::Merge {
                                        from,
                                        to: Some(oid),
                                    });
                                    cx.notify();
                                }))
                                .child(div().size(px(8.)).rounded_full().bg(o.color))
                                .child(div().flex_1().min_w_0().truncate().child(o.name.clone()))
                                .when(sel, |d| {
                                    d.child(icon("check", 14., t.colors.text_secondary))
                                })
                        }))
                        .with_scrollbar(),
                )
                .child(self.render_dialog_footer(
                    None,
                    i18n::t(i18n::MAC_SETTINGS_MERGE),
                    BtnKind::Primary,
                    to.is_none(),
                    cx,
                )),
        )
        .into_any_element()
    }
}
