//! Create / edit project dialog (overlay, form, footer) and its shared dialog chrome.
//! Owns: `render_project_dialog_overlay`, `render_project_dialog`, `dlg_*` helpers (also used by the cycle dialog).
//! Depends on: `actions` for submit / close.
use super::*;
use crate::i18n;
use crate::screens::shared::pick_tile::pick_tile;

gpui::actions!(projects, [CloseProjectDialog]);

impl Tracklet {
    /// Scrim plus the centred project dialog, when one is open.
    pub(crate) fn render_project_dialog_overlay(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let live = self.proj.dlg.map(Some);
        shared::presence::remember("project-dlg", live.as_ref());
        if live.is_some() {
            return self.render_project_dialog_live(window, cx);
        }
        self.render_ghost(
            "project-dlg",
            ui::motion::EXIT_BASE,
            cx,
            |this, d: Option<Dlg>| this.proj.dlg = d,
            |this| this.proj.dlg.take(),
            |this, cx| this.render_project_dialog_live(window, cx),
        )
    }

    fn render_project_dialog_live(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dlg = self.proj.dlg?;
        for (i, inp) in [
            &self.proj.name,
            &self.proj.summary,
            &self.proj.start,
            &self.proj.target,
        ]
        .into_iter()
        .enumerate()
        {
            self.proj.focused[i] = inp.read(cx).is_focused(window);
        }
        self.sync_initiative_focus(window, cx);
        if std::mem::take(&mut self.proj.focus_pending) {
            let inp = match dlg {
                Dlg::Triage(_) => self.proj.note.clone(),
                _ => self.proj.name.clone(),
            };
            window.defer(cx, move |w, app| {
                inp.update(app, |i, cx| i.focus(w, cx));
            });
        }
        let t = theme(cx);
        let card = match dlg {
            Dlg::Project(id) => self.render_project_dialog(id, cx),
            Dlg::Cycle(id) => self.render_cycle_dialog(id, cx),
            Dlg::Rollover(from) => self.render_rollover_dialog(from, cx),
            Dlg::Milestone(_, id) => self.render_milestone_dialog(id, cx),
            Dlg::Update(_) => self.render_update_dialog(cx),
            Dlg::CycleRule(team) => self.render_cycle_rule_dialog(team, cx),
            Dlg::SaveView(id) => self.render_view_dialog(id, cx),
            Dlg::AddToCycle(c) => self.render_add_to_cycle_dialog(c, cx),
            Dlg::Initiative(d) => self.render_initiative_dialog(d, cx),
            Dlg::Triage(action) => self.render_triage_dialog(action, window, cx),
            Dlg::DescriptionVersion {
                issue,
                version,
                deleting,
            } => self.render_description_version_dialog(issue, version, deleting, cx),
        };
        Some(shared::presence::exit_fade(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("proj-scrim")
                        .silent()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(t.colors.overlay)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.close_project_dialog(cx)
                            }),
                        ),
                )
                .child(shared::modal::dialog_slot(card, cx))
                .key_context("ProjectDialog")
                .on_action(
                    cx.listener(|this, _: &CloseProjectDialog, _, cx| {
                        this.close_project_dialog(cx)
                    }),
                ),
            "project-dlg-exit",
        ))
    }

    /// Close (x) button for dialogs.
    pub(crate) fn dlg_close_button(&self, cx: &mut Context<Self>) -> AnyElement {
        ui::icon_btn("proj-dlg-x", "x", cx)
            .accessibility_label(i18n::t(i18n::MAC_PROJECTS_CLOSE))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_project_dialog(cx)))
            .into_any_element()
    }

    /// Cancel / confirm footer shared by the project and cycle dialogs.
    pub(crate) fn dlg_footer(
        &self,
        left: Option<AnyElement>,
        primary: &'static str,
        kind: BtnKind,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .mt(px(16.))
            .flex()
            .items_center()
            .gap(px(8.))
            .children(left)
            .child(div().flex_1())
            .child(
                button(
                    "pdlg-cancel",
                    i18n::t(i18n::MAC_PROJECTS_CANCEL),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_project_dialog(cx))),
            )
            .child(button("pdlg-ok", primary, kind, disabled, cx).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| this.submit_project_dialog(cx)),
            ))
    }

    /// Small field label used inside dialogs.
    pub(crate) fn dlg_label(&self, text: &'static str, cx: &App) -> Div {
        let t = theme(cx);
        div()
            .mt(px(14.))
            .mb(px(6.))
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_secondary)
            .child(text)
    }

    fn render_project_dialog(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let err = self.proj.error.clone();
        let color = self.proj.p_color.clone();
        let empty = self.proj.name.read(cx).text().trim().is_empty();
        let l = self.lookup.clone();
        let mut users: Vec<&UserInfo> = l.users.values().filter(|u| !u.is_agent).collect();
        users.sort_by(|a, b| a.name.cmp(&b.name));
        let lead = self.proj.p_lead;
        let mut leads: Vec<AnyElement> = vec![];
        leads.push(
            segment(
                "lead-none",
                i18n::t(i18n::MAC_PROJECTS_NO_LEAD),
                lead.is_none(),
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.proj.p_lead = None;
                cx.notify();
            }))
            .into_any_element(),
        );
        for (i, u) in users.into_iter().take(4).enumerate() {
            let uid = u.id;
            leads.push(
                segment(("lead", i), u.name.clone(), lead == Some(uid), cx)
                    .gap(px(6.))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.proj.p_lead = Some(uid);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let mut states = segmented_bar("seg-project-state", cx);
        for st in PSTATE_ORDER {
            states = states.child(
                segment(
                    ("pst", st as usize),
                    pstatus(st).0,
                    self.proj.p_state == st,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.proj.p_state = st;
                    cx.notify();
                })),
            );
        }
        let fs = |i: usize| FieldState {
            error: err.is_some() && i == 0 && empty,
            disabled: false,
        };
        let colors =
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(COLOR_CHOICES.iter().enumerate().map(|(i, c)| {
                    let hex = hex_string(*c);
                    let sel = hex.eq_ignore_ascii_case(&color);
                    swatch(("pswatch", i), parse_hex(&hex), sel, cx).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.proj.p_color = hex.clone();
                            cx.notify();
                        },
                    ))
                }));
        let hue = parse_hex(&color).h;
        let symbols = div().flex().flex_wrap().gap(px(4.)).children(
            model::PROJECT_ICONS.iter().enumerate().map(|(i, name)| {
                let sel = self.proj.p_icon == Some(*name);
                let name: &'static str = name;
                pick_tile(
                    ("psymbol", i),
                    i18n::fill(
                        i18n::t(i18n::MAC_PROJECTS_SYMBOL_NAMED),
                        "name",
                        name.replace('-', " "),
                    ),
                    sel,
                    40.,
                    ui::project_tile(name, hue, 28.),
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.proj.p_icon = Some(name);
                    cx.notify();
                }))
            }),
        );
        dialog_card(
            560.,
            if id.is_some() {
                i18n::t(i18n::MAC_PROJECTS_EDIT_PROJECT)
            } else {
                i18n::t(i18n::MAC_PROJECTS_NEW_PROJECT)
            },
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_NAME), cx))
                .child(text_field(
                    "proj-name",
                    self.proj.focused[0],
                    &self.proj.name,
                    None,
                    Some(
                        div()
                            .size(px(8.))
                            .flex_none()
                            .rounded_full()
                            .bg(parse_hex(&color))
                            .into_any_element(),
                    ),
                    fs(0),
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_SUMMARY), cx))
                .child(text_field(
                    "proj-summary",
                    self.proj.focused[1],
                    &self.proj.summary,
                    None,
                    None,
                    fs(1),
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_STATUS), cx))
                .child(states)
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_LEAD), cx))
                .child(segmented_bar("seg-project-lead", cx).children(leads))
                .child(
                    div()
                        .flex()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_START_DATE), cx))
                                .child(text_field(
                                    "proj-start",
                                    self.proj.focused[2],
                                    &self.proj.start,
                                    Some("calendar"),
                                    None,
                                    fs(2),
                                    None,
                                    cx,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_TARGET_DATE), cx))
                                .child(text_field(
                                    "proj-target",
                                    self.proj.focused[3],
                                    &self.proj.target,
                                    Some("calendar"),
                                    None,
                                    fs(3),
                                    None,
                                    cx,
                                )),
                        ),
                )
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_COLOUR), cx))
                .child(colors)
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_SYMBOL), cx))
                .child(symbols)
                .children(err.map(|e| field_error(e, cx)))
                .child(self.dlg_footer(
                    id.map(|pid| {
                        button(
                            "pdlg-archive",
                            i18n::t(i18n::MAC_PROJECTS_ARCHIVE),
                            BtnKind::Ghost,
                            false,
                            cx,
                        )
                        .text_color(t.colors.danger)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.proj.dlg = None;
                            this.archive_project(pid, window, cx)
                        }))
                        .into_any_element()
                    }),
                    if id.is_some() {
                        i18n::t(i18n::MAC_PROJECTS_SAVE)
                    } else {
                        i18n::t(i18n::MAC_PROJECTS_CREATE_PROJECT)
                    },
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }
}
