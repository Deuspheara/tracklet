//! Milestone and project-update dialogs: open helpers and the two dialog cards.
//! Owns: `open_milestone_dialog`, `open_update_dialog`, `render_milestone_dialog`, `render_update_dialog`.
//! Reuses the shared project dialog inputs (`proj.name`, `proj.summary`, `proj.target`) and chrome.
use super::projects::Dlg;
use super::*;
use crate::i18n;

impl Tracklet {
    /// Open the create (`None`) or edit dialog of a milestone.
    pub(crate) fn open_milestone_dialog(
        &mut self,
        project: Uuid,
        id: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (mut name, mut desc, mut target) = (String::new(), String::new(), String::new());
        if let Some(m) = id.and_then(|id| {
            self.milestone_rows(project)
                .into_iter()
                .find(|m| m.id == id)
        }) {
            name = m.name;
            desc = m.description;
            target = m.target.map(super::projects::iso_day).unwrap_or_default();
        }
        self.proj.error = None;
        self.proj.menu = None;
        self.proj.dlg = Some(Dlg::Milestone(project, id));
        self.set_dialog_hints(
            i18n::t(i18n::MAC_PROJECTS_MILESTONE_NAME),
            i18n::t(i18n::MAC_PROJECTS_ADD_ADESCRIPTION),
            cx,
        );
        self.proj.name.update(cx, |i, cx| i.set_text(&name, cx));
        self.proj.summary.update(cx, |i, cx| i.set_text(&desc, cx));
        self.proj.target.update(cx, |i, cx| i.set_text(&target, cx));
        let inp = self.proj.name.clone();
        inp.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    /// Open the "post an update" dialog; health defaults to the project's current health.
    pub(crate) fn open_update_dialog(
        &mut self,
        project: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self
            .project_updates(project)
            .first()
            .map_or(Health::OnTrack, |u| u.health);
        self.proj.u_health = health_to_i64(current);
        self.proj.error = None;
        self.proj.dlg = Some(Dlg::Update(project));
        self.set_dialog_hints("", i18n::t(i18n::MAC_PROJECTS_WRITE_AN_UPDATE), cx);
        self.proj.summary.update(cx, |i, cx| i.set_text("", cx));
        let inp = self.proj.summary.clone();
        inp.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn render_milestone_dialog(
        &mut self,
        id: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let err = self.proj.error.clone();
        let empty = self.proj.name.read(cx).text().trim().is_empty();
        let fs = |bad: bool| FieldState {
            error: err.is_some() && bad,
            disabled: false,
        };
        dialog_card(
            480.,
            if id.is_some() {
                i18n::t(i18n::MAC_PROJECTS_EDIT_MILESTONE)
            } else {
                i18n::t(i18n::MAC_PROJECTS_NEW_MILESTONE)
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
                    "ms-name",
                    self.proj.focused[0],
                    &self.proj.name,
                    None,
                    Some(diamond(12., None, t.colors.text_tertiary).into_any_element()),
                    fs(empty),
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_DESCRIPTION), cx))
                .child(text_field(
                    "ms-desc",
                    self.proj.focused[1],
                    &self.proj.summary,
                    None,
                    None,
                    fs(false),
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_TARGET_DATE), cx))
                .child(text_field(
                    "ms-target",
                    self.proj.focused[3],
                    &self.proj.target,
                    Some("calendar"),
                    None,
                    fs(false),
                    None,
                    cx,
                ))
                .children(err.map(|e| field_error(e, cx)))
                .child(self.dlg_footer(
                    id.map(|mid| {
                        button(
                            "ms-delete",
                            i18n::t(i18n::MAC_PROJECTS_DELETE),
                            BtnKind::Ghost,
                            false,
                            cx,
                        )
                        .text_color(t.colors.danger)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.proj.dlg = None;
                            this.delete_milestone(mid, cx)
                        }))
                        .into_any_element()
                    }),
                    if id.is_some() {
                        i18n::t(i18n::MAC_PROJECTS_SAVE)
                    } else {
                        i18n::t(i18n::MAC_PROJECTS_CREATE_MILESTONE)
                    },
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }

    pub(crate) fn render_update_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let sel = self.proj.u_health;
        let mut bar = segmented_bar("seg-update-health", cx);
        for h in [Health::OnTrack, Health::AtRisk, Health::OffTrack] {
            let v = health_to_i64(h);
            bar = bar.child(
                segment(("uh", v as usize), h.label(), sel == v, cx).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.proj.u_health = v;
                        cx.notify();
                    },
                )),
            );
        }
        let empty = self.proj.summary.read(cx).text().trim().is_empty();
        dialog_card(
            520.,
            i18n::t(i18n::MAC_PROJECTS_NEW_PROJECT_UPDATE),
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_HEALTH), cx))
                .child(bar)
                .child(self.dlg_label(i18n::t(i18n::MAC_PROJECTS_WHAT_HAPPENED), cx))
                .child(text_field(
                    "upd-body",
                    self.proj.focused[1],
                    &self.proj.summary,
                    None,
                    None,
                    FieldState::default(),
                    Some(96.),
                    cx,
                ))
                .child(self.dlg_footer(
                    None,
                    i18n::t(i18n::MAC_PROJECTS_POST_UPDATE),
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }
}
