//! Project detail page: the view bar with Overview / Issues / Milestones tabs, and what the
//! page puts in the location bar.
//! Owns: `render_project_detail` (view bar + tab switch), `render_project_lead`,
//! `render_project_actions`. Milestones/updates data in `data.rs`.
//! Entry points: `Tracklet::render_project_detail`.
//! Depends on: `projects::{DetailTab, PRow}` for state, tab bodies in sibling files.
mod data;
mod dialogs;
mod issues_tab;
mod milestones_tab;
mod overview;
mod overview_chips;
mod people_menu;
mod plan_menu;
mod properties_panel;

use super::projects::{DetailTab, PRow, pstatus};
use super::*;
use crate::i18n;

impl Tracklet {
    /// Project detail page: header with tabs plus the selected tab body.
    pub(crate) fn render_project_detail(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(p) = self.project_rows_in(true).into_iter().find(|r| r.id == id) else {
            return div().flex_1().into_any_element();
        };
        let tab = self.proj.tab;
        let tabbtn =
            |key: &'static str, label: &'static str, to: DetailTab, cx: &mut Context<Self>| {
                tab_button(key, label, tab == to, cx)
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(key.to_string()))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.proj.tab = to;
                        cx.notify();
                    }))
            };
        let tabs = ui::tab_row(cx)
            .child(tabbtn(
                "pd-tab-overview",
                i18n::t(i18n::MAC_PROJECTS_OVERVIEW),
                DetailTab::Overview,
                cx,
            ))
            .child(tabbtn(
                "pd-tab-issues",
                i18n::t(i18n::MAC_PROJECTS_ISSUES),
                DetailTab::Issues,
                cx,
            ))
            .child(tabbtn(
                "pd-tab-milestones",
                i18n::t(i18n::MAC_PROJECTS_MILESTONES),
                DetailTab::Milestones,
                cx,
            ))
            .into_any_element();
        let showing_panel = self.proj.panel;
        let panel_button = ui::bar_button("pd-panel", "panel-right", showing_panel, cx)
            .tooltip_with_shortcut(i18n::t(i18n::MAC_PROJECTS_SHOW_OR_HIDE_PROPERTIES), None)
            .child(ui::trigger_bounds("pd-panel"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.proj.panel = !this.proj.panel;
                cx.notify();
            }))
            .into_any_element();
        let top = self.render_view_bar(Some(tabs), vec![panel_button], cx);
        // Narrow windows stack the rail under the overview and hide it on the other tabs.
        let narrow = self.nav.narrow_rail();
        // The insights panel takes the place of the properties rail while it shows.
        let rail_on = self.proj.panel && !self.insights_showing();
        let stacked = narrow && tab == DetailTab::Overview && rail_on;
        let panel_open = rail_on && tab != DetailTab::Issues && !narrow;
        let rail = stacked.then(|| self.render_project_properties(&p, true, cx));
        let body: AnyElement = match tab {
            DetailTab::Issues => self.render_project_issues(cx),
            DetailTab::Overview => self.render_project_overview(&p, rail, cx),
            DetailTab::Milestones => self.render_project_milestones(id, cx),
        };
        // Built even while closed: the rail slides shut before it goes.
        let panel = (!narrow && tab != DetailTab::Issues).then(|| {
            let rail = self.render_project_properties(&p, false, cx);
            let width = self.nav.rail_w;
            // The handle lies over the rail, which scrolls under it.
            let rail = div()
                .relative()
                .w(px(width))
                .flex_none()
                .h_full()
                .child(rail)
                .child(self.rail_resize_handle(cx))
                .into_any_element();
            ui::motion::collapse_x("project-rail", panel_open, width, rail)
        });
        div()
            .id("project-detail")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .children(p.archived.then(|| {
                div()
                    .h(px(36.))
                    .flex_none()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .bg(t.colors.accent_soft)
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(i18n::t(i18n::MAC_PROJECTS_PROJECT_IS_ARCHIVED))
                    .child(
                        button(
                            "pd-restore",
                            i18n::t(i18n::MAC_PROJECTS_RESTORE),
                            BtnKind::Secondary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.restore_project(id, cx),
                        )),
                    )
            }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(ui::motion::swap(
                        "project-tab",
                        tab as u8,
                        ui::motion::Enter::rise(),
                        div().flex_1().min_w_0().h_full().flex().child(body),
                    ))
                    .children(panel),
            )
            .into_any_element()
    }

    /// Beside the project's name in the location bar.
    pub(crate) fn render_project_lead(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        vec![
            ui::icon_btn("pd-more", "ellipsis", cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_PROJECTS_EDIT_PROJECT), None)
                .child(ui::trigger_bounds("pd-more"))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_project_dialog(Some(id), window, cx)
                }))
                .into_any_element(),
        ]
    }

    /// At the right end of the location bar.
    pub(crate) fn render_project_actions(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        vec![
            ui::bare_button("pd-updates", "bell", false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_PROJECTS_POST_APROJECT_UPDATE), None)
                .child(ui::trigger_bounds("pd-updates"))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_update_dialog(id, window, cx)
                }))
                .into_any_element(),
            ui::bare_button("pd-link", "link", false, cx)
                .tooltip_with_shortcut(
                    i18n::t(i18n::MAC_PROJECTS_COPY_LINK),
                    crate::keymap::shortcut_for("tracklet::CopyLink"),
                )
                .child(ui::trigger_bounds("pd-link"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_link(cx)))
                .into_any_element(),
        ]
    }
}
