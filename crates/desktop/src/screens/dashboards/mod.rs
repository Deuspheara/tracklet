//! Dashboards: the list of them, and the page of one with its charts in two columns.
//!
//! Owns: `render_dashboards`, `render_dashboard`, `dashboard_name`. Parts: `tile` (one chart),
//! `menus`, `data` (what the charts count), `state`, `capture`.
//! Entry points: `View::Dashboards`, `View::Dashboard`.
//! Depends on: `app/actions/dashboards.rs`.
mod capture;
mod data;
mod menus;
mod state;
mod tile;

use super::*;
use crate::i18n;
use crate::screens::empty_states::{Art, cta, empty_block};
use state::DashMenu;
pub use state::DashUi;
pub(crate) use state::PulseTab;
#[cfg(test)]
pub(crate) use state::TileData;
use ui::HoverRowExt as _;
use ui::TextInput;

/// The width a chart asks for: two stand side by side where both fit (px).
const TILE_BASIS: f32 = 440.;

impl Tracklet {
    pub(crate) fn dashboard_name(&self, id: Uuid) -> String {
        self.dashboard(id).map_or_else(
            || i18n::t(i18n::MAC_DASHBOARDS_DASHBOARD).to_string(),
            |d| d.name,
        )
    }

    pub(crate) fn render_dashboards(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let all = self.dashboards();
        if all.is_empty() {
            let new = cta(
                "empty-new-dashboard",
                i18n::t(i18n::MAC_DASHBOARDS_NEW_DASHBOARD),
                None,
                cx,
            )
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("empty-new-dashboard".to_string()))
            })
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.create_dashboard(window, cx)),
            )
            .into_any_element();
            return empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_DASHBOARDS_NO_DASHBOARDS_YET),
                Some(i18n::t(i18n::MAC_DASHBOARDS_KEEP_SEVERAL_CHARTS_TOGETHER_FOR_THE).into()),
                vec![new],
                false,
                cx,
            );
        }
        let rows: Vec<AnyElement> = all
            .into_iter()
            .enumerate()
            .map(|(i, d)| {
                let id = d.id;
                let charts = match d.tiles().len() {
                    1 => i18n::t(i18n::MAC_DASHBOARDS_1_CHART).to_string(),
                    n => i18n::fill(i18n::t(i18n::MAC_DASHBOARDS_CHARTS), "count", n),
                };
                let by = self.lookup.user_name(d.creator);
                div()
                    .id(("dash-row", i))
                    .pressable(d.name.clone())
                    .relative()
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(format!("dash-row-{i}")))
                    })
                    .h(px(44.))
                    .flex_none()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .cursor_pointer()
                    .hover_row(cx)
                    .child(icon("chart-column", 16., t.colors.text_tertiary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(d.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(format!("{charts} \u{b7} {by}")),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_view(View::Dashboard(id), window, cx)
                    }))
                    .into_any_element()
            })
            .collect();
        div()
            .id("dashboards")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("dashboards-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows)
                    .with_scrollbar(),
            )
            .into_any_element()
    }

    pub(crate) fn render_dashboard(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(d) = self.dashboard(id) else {
            let back = empty_states::secondary(
                "dash-back",
                i18n::t(i18n::MAC_DASHBOARDS_ALL_DASHBOARDS),
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.set_view(View::Dashboards, window, cx)
            }))
            .into_any_element();
            return empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_DASHBOARDS_DASHBOARD_NOT_FOUND),
                Some(i18n::t(i18n::MAC_DASHBOARDS_IT_NO_LONGER_EXISTS).into()),
                vec![back],
                false,
                cx,
            );
        };
        self.sync_dashboard_name(&d.name, id, cx);
        let data = self.dashboard_data(&d);
        let cell = || div().flex_basis(px(TILE_BASIS)).flex_grow(1.).min_w_0();
        let mut tiles: Vec<AnyElement> = d
            .tiles()
            .iter()
            .zip(data.iter())
            .enumerate()
            .map(|(i, ((_, tile), data))| {
                let card = self.render_dashboard_tile(i, tile, data, cx);
                cell().p(px(8.)).child(card).into_any_element()
            })
            .collect();
        // An empty cell keeps the last chart of an odd number at half width.
        if tiles.len() % 2 == 1 {
            tiles.push(cell().into_any_element());
        }
        let name: &gpui::Entity<TextInput> = &self.dash.name;
        // The title of the page; its actions stand in the location bar.
        let top = div()
            .h(px(52.))
            .flex_none()
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("dash-name")
                    .flex_1()
                    .min_w_0()
                    .relative()
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe("dash-name".to_string()))
                    })
                    .text_size(px(18.))
                    .font_weight(FontWeight(600.))
                    .text_color(t.colors.text)
                    .child(name.clone()),
            );
        div()
            .id("dashboard")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(
                div()
                    .id("dashboard-page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .child(div().flex().flex_wrap().children(tiles))
                    .with_scrollbar(),
            )
            .children(shared::popover::leaving(
                self,
                cx,
                "dash-menu",
                |t| t.dash.menu,
                |t, v| t.dash.menu = v,
                |t, cx| t.render_dashboard_menu(&d, cx),
            ))
            .into_any_element()
    }

    /// Put the stored name in the field when the page or the stored name changed.
    fn sync_dashboard_name(&mut self, name: &str, id: Uuid, cx: &mut Context<Self>) {
        if self.dash.name_of == Some(id) && self.dash.name_stored == name {
            return;
        }
        self.dash.name_of = Some(id);
        self.dash.name_stored = name.to_string();
        self.dash.name.update(cx, |i, cx| i.set_text(name, cx));
    }
    /// The list's action in the location bar.
    pub(crate) fn render_dashboards_actions(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // An empty list offers it in the middle of the page instead.
        if self.dashboards().is_empty() {
            return vec![];
        }
        vec![
            ui::bare_text_button(
                "dash-new",
                i18n::t(i18n::MAC_DASHBOARDS_NEW_DASHBOARD),
                Some("plus"),
                cx,
            )
            .child(ui::trigger_bounds("dash-new"))
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.create_dashboard(window, cx)),
            )
            .into_any_element(),
        ]
    }

    /// Beside the dashboard's name in the location bar.
    pub(crate) fn render_dashboard_lead(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.dashboard(id).is_none() {
            return vec![];
        }
        let more = ui::icon_btn("dash-more", "ellipsis", cx)
            .accessibility_label(i18n::t(i18n::MAC_DASHBOARDS_DASHBOARD_ACTIONS))
            .child(ui::trigger_bounds("dash-more"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_dashboard_menu(DashMenu::Page(id), cx)
            }));
        let add = ui::bare_text_button(
            "dash-add",
            i18n::t(i18n::MAC_DASHBOARDS_ADD_CHART),
            Some("plus"),
            cx,
        )
        .child(ui::trigger_bounds("dash-add"))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.add_tile(id, cx)));
        // The menu only holds "Delete".
        let more = self
            .may_delete(ModelKind::Dashboard, id)
            .then(|| more.into_any_element());
        more.into_iter().chain([add.into_any_element()]).collect()
    }
}
