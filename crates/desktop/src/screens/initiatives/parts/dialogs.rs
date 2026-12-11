//! The initiative dialogs, in the shared dialog frame of the planning screens: create / edit,
//! and post a status update.
//!
//! Owns: `render_initiative_dialog`, `sync_initiative_focus`.
//! Entry points: the project dialog dispatcher (`Dlg::Initiative`).
//! Depends on: `screens::projects` dialog chrome (`dlg_label`, `dlg_footer`).
use super::super::*;
use crate::data::{INITIATIVE_STATUSES, health_to_i64, initiative_status};
use crate::i18n;
use crate::screens::settings::{COLOR_CHOICES, hex_string};

impl Tracklet {
    /// Which field of the dialog holds focus (their borders say so).
    pub(crate) fn sync_initiative_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        let focused = self.init_ui.inputs().map(|i| i.read(cx).is_focused(window));
        self.init_ui.focused = focused;
    }

    pub(crate) fn render_initiative_dialog(
        &mut self,
        dlg: InitDlg,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match dlg {
            InitDlg::Edit(id) => self.render_initiative_form(id, cx),
            InitDlg::Update(_) => self.render_initiative_update_form(cx),
        }
    }

    fn render_initiative_form(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let err = self.init_ui.error.clone();
        let color = self.init_ui.color.clone();
        let empty = self.init_ui.name.read(cx).text().trim().is_empty();
        let fs = |bad: bool| FieldState {
            error: err.is_some() && bad,
            disabled: false,
        };
        let mut statuses = segmented_bar("seg-initiative-status", cx);
        for status in INITIATIVE_STATUSES {
            let on = self.init_ui.status == status;
            statuses = statuses.child(
                segment(
                    ("ist", status as usize),
                    initiative_status(status).0,
                    on,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.init_ui.status = status;
                    cx.notify();
                })),
            );
        }
        let owner = self.init_ui.owner.map(|u| self.lookup.user_name(u));
        let owner_field =
            div().flex().child(
                div()
                    .id("init-form-owner")
                    .pressable(i18n::t(i18n::MAC_INITIATIVES_OWNER))
                    .relative()
                    .child(ui::trigger_bounds("init-form-owner"))
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe("init-form-owner".to_string()))
                    })
                    .h(px(32.))
                    .min_w(px(200.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(t.radii.md)
                    .border_1()
                    .border_color(t.colors.border_strong)
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .child(match &owner {
                        Some(n) => avatar(n, false, 16.).into_any_element(),
                        None => icon("circle-user-round", 16., t.colors.text_quaternary)
                            .into_any_element(),
                    })
                    .child(div().flex_1().child(
                        owner.unwrap_or_else(|| i18n::t(i18n::MAC_INITIATIVES_NO_OWNER).into()),
                    ))
                    .child(icon("chevron-down", 12., t.colors.text_meta))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.toggle_initiative_menu(InitMenu::FormOwner, cx)
                    })),
            );
        let swatches =
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(COLOR_CHOICES.iter().enumerate().map(|(i, c)| {
                    let hex = hex_string(*c);
                    let on = hex.eq_ignore_ascii_case(&color);
                    swatch(("iswatch", i), parse_hex(&hex), on, cx).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.init_ui.color = hex.clone();
                            cx.notify();
                        },
                    ))
                }));
        let focused = self.init_ui.focused;
        let title = if id.is_some() {
            i18n::t(i18n::MAC_INITIATIVES_EDIT_INITIATIVE)
        } else {
            i18n::t(i18n::MAC_INITIATIVES_NEW_INITIATIVE)
        };
        let delete = id.map(|iid| {
            button(
                "idlg-delete",
                i18n::t(i18n::MAC_INITIATIVES_DELETE),
                BtnKind::Ghost,
                false,
                cx,
            )
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("idlg-delete".to_string()))
            })
            .text_color(t.colors.danger)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.proj.dlg = None;
                this.delete_initiative_and_leave(iid, window, cx)
            }))
            .into_any_element()
        });
        let primary = if id.is_some() {
            i18n::t(i18n::MAC_INITIATIVES_SAVE)
        } else {
            i18n::t(i18n::MAC_INITIATIVES_CREATE_INITIATIVE)
        };
        let under = self
            .init_ui
            .parent
            .filter(|_| id.is_none())
            .and_then(|p| self.initiative(p))
            .map(|p| {
                div()
                    .mb(px(8.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::fill(
                        i18n::t(i18n::MAC_INITIATIVES_GOES_UNDER),
                        "name",
                        &p.name,
                    ))
            });
        dialog_card(560., title, self.dlg_close_button(cx), cx)
            .child(
                div()
                    .p(px(20.))
                    .pt(px(6.))
                    .children(under)
                    .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_NAME), cx))
                    .child(text_field(
                        "init-field-name",
                        focused[0],
                        &self.init_ui.name,
                        None,
                        Some(
                            div()
                                .size(px(8.))
                                .flex_none()
                                .rounded_full()
                                .bg(parse_hex(&color))
                                .into_any_element(),
                        ),
                        fs(empty),
                        None,
                        cx,
                    ))
                    .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_SUMMARY), cx))
                    .child(text_field(
                        "init-field-summary",
                        focused[1],
                        &self.init_ui.summary,
                        None,
                        None,
                        fs(false),
                        None,
                        cx,
                    ))
                    .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_DESCRIPTION), cx))
                    .child(text_field(
                        "init-field-description",
                        focused[2],
                        &self.init_ui.description,
                        None,
                        None,
                        fs(false),
                        Some(96.),
                        cx,
                    ))
                    .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_STATUS), cx))
                    .child(statuses)
                    .child(
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_OWNER), cx))
                                    .child(owner_field),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(
                                        self.dlg_label(
                                            i18n::t(i18n::MAC_INITIATIVES_TARGET_DATE),
                                            cx,
                                        ),
                                    )
                                    .child(text_field(
                                        "init-field-target",
                                        focused[3],
                                        &self.init_ui.target,
                                        Some("calendar"),
                                        None,
                                        fs(true),
                                        None,
                                        cx,
                                    )),
                            ),
                    )
                    .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_COLOUR), cx))
                    .child(swatches)
                    .children(err.map(|e| field_error(e, cx)))
                    .child(self.dlg_footer(delete, primary, BtnKind::Primary, empty, cx))
                    .children(self.render_initiative_form_menu(cx)),
            )
            .into_any_element()
    }

    fn render_initiative_update_form(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.init_ui.health;
        let mut bar = segmented_bar("seg-initiative-health", cx);
        for h in [Health::OnTrack, Health::AtRisk, Health::OffTrack] {
            let v = health_to_i64(h);
            bar = bar.child(
                segment(("iuh", v as usize), h.label(), selected == v, cx).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.init_ui.health = v;
                        cx.notify();
                    },
                )),
            );
        }
        let empty = self.init_ui.body.read(cx).text().trim().is_empty();
        dialog_card(
            520.,
            i18n::t(i18n::MAC_INITIATIVES_NEW_INITIATIVE_UPDATE),
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_HEALTH), cx))
                .child(bar)
                .child(self.dlg_label(i18n::t(i18n::MAC_INITIATIVES_WHAT_CHANGED), cx))
                .child(text_field(
                    "init-field-body",
                    self.init_ui.focused[4],
                    &self.init_ui.body,
                    None,
                    None,
                    FieldState::default(),
                    Some(96.),
                    cx,
                ))
                .child(self.dlg_footer(
                    None,
                    i18n::t(i18n::MAC_INITIATIVES_POST_UPDATE),
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }
}
