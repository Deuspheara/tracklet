//! The menus of a dashboard page: the choices of a chart, its actions and the page's.
//!
//! Owns: `render_dashboard_menu`, `toggle_dashboard_menu`.
//! Depends on: `app/actions/dashboards.rs`.
use super::state::{DashMenu, TilePick};
use super::tile::tile_key;
use super::*;
use crate::data::insights::{Dimension, Measure};
use crate::data::{DashboardRow, Tile, TileKind, TileScope};
use crate::i18n;
use crate::screens::projects::menu_heading;

/// One choice of a tile's menu: its label, whether it is chosen, and the tile it makes.
type Choice = (Option<&'static str>, String, bool, Tile);

impl Tracklet {
    pub(super) fn toggle_dashboard_menu(&mut self, menu: DashMenu, cx: &mut Context<Self>) {
        self.dash.menu = (self.dash.menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    fn tile_choices(&self, tile: &Tile, pick: TilePick) -> Vec<Choice> {
        let with = |change: &dyn Fn(&mut Tile)| {
            let mut next = tile.clone();
            change(&mut next);
            let on = next == *tile;
            (on, next)
        };
        let choice = |head, label: String, change: &dyn Fn(&mut Tile)| {
            let (on, next) = with(change);
            (head, label, on, next)
        };
        match pick {
            TilePick::Kind => TileKind::ALL
                .into_iter()
                .map(|k| choice(None, k.name().into(), &|t| t.kind = k))
                .collect(),
            TilePick::Measure => Measure::ALL
                .into_iter()
                .map(|m| choice(None, m.name().into(), &|t| t.measure = m))
                .collect(),
            TilePick::Slice => Dimension::ALL
                .into_iter()
                .map(|d| choice(None, d.name().into(), &|t| t.slice = d))
                .collect(),
            TilePick::Segment => std::iter::once(choice(
                None,
                i18n::t(i18n::MAC_DASHBOARDS_NO_SPLIT).into(),
                &|t| t.segment = None,
            ))
            .chain(
                Dimension::ALL
                    .into_iter()
                    .filter(|d| *d != tile.slice)
                    .map(|d| choice(None, d.name().into(), &|t| t.segment = Some(d))),
            )
            .collect(),
            TilePick::Scope => {
                let l = &self.lookup;
                let mut v = vec![choice(
                    None,
                    i18n::t(i18n::MAC_DASHBOARDS_ALL_ISSUES).into(),
                    &|t| t.scope = TileScope::All,
                )];
                let groups: [(&str, Vec<(TileScope, String)>); 3] = [
                    (
                        i18n::t(i18n::MAC_DASHBOARDS_TEAMS),
                        l.teams
                            .iter()
                            .map(|t| (TileScope::Team(t.id), t.name.clone()))
                            .collect(),
                    ),
                    (
                        i18n::t(i18n::MAC_DASHBOARDS_PROJECTS),
                        l.projects
                            .iter()
                            .map(|p| (TileScope::Project(p.id), p.name.clone()))
                            .collect(),
                    ),
                    (
                        i18n::t(i18n::MAC_DASHBOARDS_SAVED_VIEWS),
                        l.views
                            .iter()
                            .map(|v| (TileScope::View(v.0), v.1.clone()))
                            .collect(),
                    ),
                ];
                for (head, scopes) in groups {
                    for (i, (scope, name)) in scopes.into_iter().enumerate() {
                        let head = (i == 0).then_some(head);
                        v.push(choice(head, name, &|t| t.scope = scope));
                    }
                }
                v
            }
            TilePick::More => vec![],
        }
    }

    pub(super) fn render_dashboard_menu(
        &mut self,
        d: &DashboardRow,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.dash.menu?;
        let id = d.id;
        let (key, name) = match menu {
            DashMenu::Tile(i, pick) => (
                tile_key(i, pick),
                i18n::t(i18n::MAC_DASHBOARDS_CHART_OPTIONS),
            ),
            DashMenu::Page(_) => (
                "dash-more".to_string(),
                i18n::t(i18n::MAC_DASHBOARDS_DASHBOARD_ACTIONS),
            ),
        };
        let anchor = shared::popover::trigger(cx, &key)?;
        let mut pop = ui::nav_menu("dash-menu", name, anchor, popover_shell(220., cx));
        match menu {
            DashMenu::Page(_) => {
                pop = pop.item(self.dashboard_action(
                    "dash-delete",
                    i18n::t(i18n::MAC_DASHBOARDS_DELETE_DASHBOARD),
                    true,
                    move |this, window, cx| this.delete_dashboard(id, window, cx),
                    cx,
                ));
            }
            DashMenu::Tile(i, pick) => {
                let tiles = d.tiles();
                let (at, tile) = tiles.get(i)?.clone();
                if pick == TilePick::More {
                    for (show, key, label, by) in [
                        (
                            i > 0,
                            "dash-earlier",
                            i18n::t(i18n::MAC_DASHBOARDS_MOVE_EARLIER),
                            -1isize,
                        ),
                        (
                            i + 1 < tiles.len(),
                            "dash-later",
                            i18n::t(i18n::MAC_DASHBOARDS_MOVE_LATER),
                            1,
                        ),
                    ] {
                        if show {
                            // Past any tile this build cannot draw.
                            let to = tiles[i.saturating_add_signed(by)].0;
                            let step = to as isize - at as isize;
                            pop = pop.item(self.dashboard_action(
                                key,
                                label,
                                false,
                                move |this, _, cx| this.move_tile(id, at, step, cx),
                                cx,
                            ));
                        }
                    }
                    pop = pop.item(self.dashboard_action(
                        "dash-remove",
                        i18n::t(i18n::MAC_DASHBOARDS_REMOVE_CHART),
                        true,
                        move |this, _, cx| this.remove_tile(id, at, cx),
                        cx,
                    ));
                } else {
                    let t = theme(cx);
                    let check = t.colors.text_secondary;
                    for (n, (head, label, on, next)) in
                        self.tile_choices(&tile, pick).into_iter().enumerate()
                    {
                        if let Some(head) = head {
                            pop = pop.child(menu_heading(head, cx));
                        }
                        let row = menu_row(("dash-choice", n), false, cx)
                            .relative()
                            .when(ui::probes_enabled(), |d| {
                                d.child(ui::probe(format!("dash-choice-{n}")))
                            })
                            .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                            .when(on, |d| d.child(icon("check", 12., check)));
                        let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                            this.dash.menu = None;
                            this.change_tile(id, at, next.clone(), cx);
                            cx.notify();
                        });
                        pop = pop.item(ui::NavItem::new(row, set).choice(on).label(label));
                    }
                }
            }
        }
        Some(
            pop.max_height(px(360.))
                .page(key)
                .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                    this.dash.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    fn dashboard_action(
        &self,
        key: &'static str,
        label: &'static str,
        danger: bool,
        run: impl Fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>) + 'static,
        cx: &mut Context<Self>,
    ) -> ui::NavItem {
        let row = menu_row(key, danger, cx)
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(key.to_string()))
            })
            .child(label);
        let act = shared::popover::dismiss_with(cx, move |this, window, cx| {
            this.dash.menu = None;
            run(this, window, cx);
            cx.notify();
        });
        ui::NavItem::new(row, act).label(label)
    }
}
