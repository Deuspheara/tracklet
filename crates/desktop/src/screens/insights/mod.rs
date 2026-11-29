//! Insights: a side panel of charts over the issues the current list or board shows (filters
//! included): a breakdown by one property with an optional second, and created vs completed
//! over time. Clicking a column or row filters the view.
//!
//! Owns: `render_insights_dock` (the panel's slot at the right of the page). State in `state`,
//! mutations in `actions`, keys in `keys`, drawing in `parts/`.
//! Entry points: `Tracklet::render_insights_dock`, `toggle_insights`, `wire_insights_toggle`.
//! Depends on: `data::insights` (pure analysis), `ui::column_chart`.
mod actions;
mod keys;
mod parts;
mod state;

use super::projects::DetailTab;
use super::*;
use crate::data::insights::Unit;
use crate::data::{Clause, Op, Val};
pub(crate) use parts::Look;
pub(crate) use state::ColourSlots;
pub use state::InsightsState;
use state::*;
pub(crate) use state::{Choice as InsightsChoice, InsightsTab};

/// Panel width in a roomy window and in a narrow one (px).
const WIDE_W: f32 = 400.;
const NARROW_W: f32 = 340.;
/// Window width under which the narrow panel is used (px).
const NARROW_BELOW: f32 = 1200.;

impl Tracklet {
    /// The panel's slot beside the page: it slides open and shut. `None` on pages without one.
    pub(crate) fn render_insights_dock(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.insights_available() {
            // Left for a page without the panel: its focus must not stay behind.
            if self.insights.panel.contains_focused(window, cx) {
                window.focus(&self.focus, cx);
            }
            return None;
        }
        let open = self.insights.open;
        let width = if f32::from(window.viewport_size().width) < NARROW_BELOW {
            NARROW_W
        } else {
            WIDE_W
        };
        let closing = self
            .insights
            .closed_at
            .is_some_and(|t| t.elapsed() < ui::motion::SLOW * 2);
        let content = if open || closing {
            if open {
                self.refresh_insights(cx);
            }
            self.render_insights_panel(width, cx)
        } else {
            div().into_any_element()
        };
        Some(ui::motion::collapse_x("insights-dock", open, width, content).into_any_element())
    }
}
