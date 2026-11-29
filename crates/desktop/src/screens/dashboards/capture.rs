//! Capture-only states of Pulse and the dashboards (`--route pulse|dashboards|dashboard
//! [--state empty|kinds|scope-menu|more-menu]`).
//!
//! Owns: `dashboard_capture`.
//! Entry points: `harness::capture::routes` calls it.
//! Not allowed: use outside the offscreen harness.
use super::state::{DashMenu, TilePick};
use super::*;
use crate::data::insights::{Dimension, Measure};
use crate::data::{Tile, TileKind};

impl Tracklet {
    /// Whether `route` is one of these pages (it is then shown in `state`).
    pub(crate) fn dashboard_capture(
        &mut self,
        route: &str,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let state = state.unwrap_or("");
        match route {
            "pulse" => self.set_view(View::Pulse, window, cx),
            "dashboards" => {
                if state != "empty" {
                    self.create_dashboard(window, cx);
                }
                self.set_view(View::Dashboards, window, cx);
            }
            "dashboard" => {
                self.create_dashboard(window, cx);
                let View::Dashboard(id) = self.view else {
                    return true;
                };
                match state {
                    "kinds" => {
                        let number = Tile {
                            kind: TileKind::Number,
                            measure: Measure::Estimate,
                            ..Tile::default()
                        };
                        let split = Tile {
                            slice: Dimension::Project,
                            segment: Some(Dimension::Priority),
                            ..Tile::default()
                        };
                        self.change_tile(id, 0, number, cx);
                        self.change_tile(id, 1, split, cx);
                    }
                    "scope-menu" => self.dash.menu = Some(DashMenu::Tile(0, TilePick::Scope)),
                    "more-menu" => self.dash.menu = Some(DashMenu::Tile(1, TilePick::More)),
                    _ => {}
                }
            }
            _ => return false,
        }
        true
    }
}
