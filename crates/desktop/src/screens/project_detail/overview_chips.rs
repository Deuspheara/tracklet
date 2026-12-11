//! Project overview property chips (status, lead, members, teams, dates, health).
//! Owns: `overview_chips`, `pd_menu_chip`, `pd_chip`.
//! Depends on: `projects::PRow`.
use super::projects::PdMenu;
use super::*;
use crate::i18n;

impl Tracklet {
    /// A 28 px property chip that opens an inline menu.
    pub(super) fn pd_menu_chip(
        &self,
        key: &'static str,
        lead: AnyElement,
        label: String,
        menu: PdMenu,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let open = self.proj.pd_menu == Some(menu);
        div()
            .id(key)
            .pressable(label.clone())
            .h(px(28.))
            .px(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .border_1()
            .border_color(if open {
                t.colors.border_strong
            } else {
                t.colors.border_subtle
            })
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_secondary)
            .cursor_pointer()
            .hover(|d| d.text_color(t.colors.text))
            .hover_bg(t.colors.row_hover, px(14.))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.proj.pd_menu = (this.proj.pd_menu != Some(menu)).then_some(menu);
                cx.notify();
            }))
            .child(ui::trigger_bounds(key))
            .when(ui::probes_enabled(), |d| {
                d.relative().child(ui::probe(key.to_string()))
            })
            .child(lead)
            .child(label)
            .into_any_element()
    }

    /// A 28 px property chip of the overview.
    fn pd_chip(
        &self,
        key: &'static str,
        lead: AnyElement,
        label: String,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .id(key)
            .pressable(label.clone())
            .h(px(28.))
            .px(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .border_1()
            .border_color(t.colors.border_subtle)
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_secondary)
            .cursor_pointer()
            .hover(|d| d.text_color(t.colors.text))
            .hover_bg(t.colors.row_hover, px(14.))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_project_dialog(Some(id), window, cx)
            }))
            .child(lead)
            .child(label)
            .into_any_element()
    }

    /// The initiatives of the project: one by name (in its colour), several as a count.
    fn pd_initiative_chip(&self, project: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let mine = self.project_initiatives(project);
        let (label, color) = match mine.as_slice() {
            [] => (
                i18n::t(i18n::MAC_PROJECTS_INITIATIVE).to_string(),
                t.colors.text_tertiary,
            ),
            [one] => (one.name.clone(), one.color),
            many => (
                i18n::fill(i18n::t(i18n::MAC_PROJECTS_N_INITIATIVES), "n", many.len()),
                t.colors.text_tertiary,
            ),
        };
        self.pd_menu_chip(
            "pc-initiatives",
            icon("target", 14., color).into_any_element(),
            label,
            PdMenu::Initiatives,
            cx,
        )
    }

    /// The chip row of the overview header (wraps; every chip keeps its size).
    pub(super) fn overview_chips(&mut self, p: &PRow, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let id = p.id;
        let (sname, skind) = pstatus(p.state);
        let mut chips: Vec<AnyElement> = vec![
            self.pd_menu_chip(
                "pc-status",
                status_icon(skind, t.status_color(skind), 14.),
                sname.into(),
                PdMenu::Status,
                cx,
            ),
            self.pd_menu_chip(
                "pc-lead",
                match &p.lead {
                    Some((_, n)) => avatar(n, false, 16.).into_any_element(),
                    None => {
                        icon("circle-user-round", 16., t.colors.text_quaternary).into_any_element()
                    }
                },
                p.lead
                    .as_ref()
                    .map_or(i18n::t(i18n::MAC_PROJECTS_NO_LEAD).into(), |l| l.1.clone()),
                PdMenu::Lead,
                cx,
            ),
            self.pd_menu_chip(
                "pc-members",
                icon("users", 14., t.colors.text_tertiary).into_any_element(),
                match self.project_members(id).len() {
                    0 => i18n::t(i18n::MAC_PROJECTS_MEMBERS).to_string(),
                    1 => i18n::t(i18n::MAC_PROJECTS_ONE_MEMBER).to_string(),
                    n => i18n::fill(i18n::t(i18n::MAC_PROJECTS_N_MEMBERS), "n", n),
                },
                PdMenu::Members,
                cx,
            ),
            self.pd_menu_chip(
                "pc-teams",
                icon("copy", 14., t.colors.text_tertiary).into_any_element(),
                {
                    let names: Vec<String> = self
                        .project_teams(id)
                        .into_iter()
                        .filter_map(|tid| self.lookup.team(tid).map(|t| t.key.clone()))
                        .collect();
                    if names.is_empty() {
                        i18n::t(i18n::MAC_PROJECTS_TEAMS).to_string()
                    } else {
                        names.join(", ")
                    }
                },
                PdMenu::Teams,
                cx,
            ),
            self.pd_chip(
                "pc-start",
                icon("calendar", 14., t.colors.text_tertiary).into_any_element(),
                p.start
                    .map_or(i18n::t(i18n::MAC_PROJECTS_START_DATE).into(), fmt_day),
                id,
                cx,
            ),
            self.pd_chip(
                "pc-target",
                icon("target", 14., t.colors.text_tertiary).into_any_element(),
                p.target
                    .map_or(i18n::t(i18n::MAC_PROJECTS_TARGET_DATE).into(), fmt_day),
                id,
                cx,
            ),
            self.pd_initiative_chip(id, cx),
        ];
        chips.splice(1..1, self.plan_chips(p, cx));
        if let Some(h) = p.health {
            chips.push(health_pill(h, cx).into_any_element());
        }
        chips
    }
}
