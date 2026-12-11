//! Projects screen: `render_projects` (list or timeline, of the workspace or one team) and the view menu.
//! Owns: public surface of the projects module (re-exports of state, date helpers and actions).
//! Entry points: `Tracklet::render_projects`, `Tracklet::render_projects_menu`.
//! Depends on: `crate::app`, `crate::data`, `ui`. Detail page lives in `project_detail`, cycles in `cycles`.
mod actions;
mod arrange;
mod capture_hook;
mod capture_plans;
mod dates;
mod list_mode;
mod menus;
mod project_dialog;
mod rows;
mod scope_tabs;
mod state;
mod timeline;
mod timeline_deps;
mod timeline_drag;

use super::settings::{COLOR_CHOICES, hex_string};
use super::*;
use crate::i18n;
pub(crate) use arrange::Heading;
pub use arrange::{DepFilter, ProjGroup, ProjOrder};
pub(crate) use dates::{civil_from_days, iso_day, parse_day};
use gpui::{Div, Entity, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollEvent, Subscription};
pub(crate) use menus::{label_dot, menu_heading};
use model::Entity as _;
use protocol::Op;
pub use state::{DetailTab, Dlg, PdMenu, ProjMenu, ProjMode, ProjUi, Zoom};
pub(crate) use state::{PRow, PSTATE_ORDER, pstatus, status_rank};
use std::collections::BTreeSet;
pub(crate) use timeline_drag::{DragMode, TlDrag};
use web_time::Instant;

impl Tracklet {
    // ------------------------------------------------------------------ screen
    /// Projects screen: list or timeline depending on `ProjUi::mode`.
    pub(crate) fn render_projects(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let rows = self.shown_projects();
        let mode = self.proj.mode;
        let tabs = ui::tab_row(cx)
            .children(self.render_project_scope_tabs(cx))
            .into_any_element();
        let filtering = self.projects_filtered();
        let toggle = |menu: ProjMenu| {
            move |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                this.proj.menu = (this.proj.menu != Some(menu)).then_some(menu);
                cx.notify();
            }
        };
        let mut controls = vec![
            ui::bar_button("proj-filter", "list-filter", filtering, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_PROJECTS_FILTER), None)
                .child(ui::trigger_bounds("proj-filter"))
                .on_click(cx.listener(toggle(ProjMenu::Filter)))
                .into_any_element(),
        ];
        if mode == ProjMode::Timeline {
            controls.push(
                ui::bar_text_button("proj-today", i18n::t(i18n::MAC_PROJECTS_TODAY), None, cx)
                    .child(ui::trigger_bounds("proj-today"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.proj.pan = 0.;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
            controls.push(
                ui::bar_text_button("proj-zoom", self.proj.zoom.label(), None, cx)
                    .child(ui::trigger_bounds("proj-zoom"))
                    .child(
                        div()
                            .relative()
                            .child(icon("chevron-down", 12., t.colors.text_meta)),
                    )
                    .on_click(cx.listener(toggle(ProjMenu::Zoom)))
                    .into_any_element(),
            );
        }
        controls.push(
            ui::bar_button("proj-display", "sliders-horizontal", false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_PROJECTS_DISPLAY), None)
                .child(ui::trigger_bounds("proj-display"))
                .on_click(cx.listener(toggle(ProjMenu::Display)))
                .into_any_element(),
        );
        let top = self.render_view_bar(Some(tabs), controls, cx);
        let body = if rows.is_empty() {
            self.render_projects_empty(filtering, cx)
        } else if mode == ProjMode::List {
            self.render_projects_list(rows, cx)
        } else {
            self.render_projects_timeline(rows, cx)
        };
        div()
            .id("projects")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(body)
            .children(self.render_projects_menu(cx))
            .into_any_element()
    }

    /// The projects page's actions in the location bar.
    pub(crate) fn render_projects_actions(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            ui::bare_button("proj-link", "link", false, cx)
                .tooltip_with_shortcut(
                    i18n::t(i18n::MAC_PROJECTS_COPY_LINK),
                    crate::keymap::shortcut_for("tracklet::CopyLink"),
                )
                .child(ui::trigger_bounds("proj-link"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_link(cx)))
                .into_any_element(),
            ui::bare_text_button(
                "add-project",
                i18n::t(i18n::MAC_PROJECTS_ADD_PROJECT),
                Some("plus"),
                cx,
            )
            .child(ui::trigger_bounds("add-project"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_project_dialog(None, window, cx)
            }))
            .into_any_element(),
        ]
    }
}
