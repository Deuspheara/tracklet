//! Computing the charts of the dashboard on screen, only when what they count may have changed.
//!
//! Owns: `Tracklet::{dashboard_data, commit_dashboard_name}`.
//! Depends on: `data::insights`, `data::dashboards`.
use super::state::{CacheKey, TileData};
use crate::app::Tracklet;
use crate::data::insights::{aggregate, collect, trend};
use crate::data::{DashboardRow, TileKind, tile_issue_ids, today};
use gpui::Context;
use model::{ModelKind, STATE_DONE};
use std::rc::Rc;

impl Tracklet {
    /// One entry per readable tile of `d`, in order.
    pub(crate) fn dashboard_data(&mut self, d: &DashboardRow) -> Rc<Vec<TileData>> {
        let key = CacheKey {
            dashboard: d.id,
            epoch: self.insights.epoch,
            tiles: serde_json::to_string(&d.raw).unwrap_or_default(),
            today: today(),
        };
        if let Some((held, data)) = &self.dash.cache
            && *held == key
        {
            return data.clone();
        }
        let mut data = vec![];
        for (_, tile) in d.tiles() {
            let lookup = self.lookup.clone();
            let facts = self.sync.read(|c| {
                let ids = tile_issue_ids(c, &lookup, tile.scope, key.today);
                collect(c, &ids, &lookup)
            });
            // Completion dates come from history, which is fetched when first needed.
            if tile.measure.is_duration() || tile.kind == TileKind::Trend {
                for f in &facts {
                    if f.kind == STATE_DONE && f.done.is_none() && self.dash.wanted.insert(f.id) {
                        self.sync.want(ModelKind::IssueHistory, "issue_id", f.id);
                    }
                }
            }
            data.push(match tile.kind {
                TileKind::Columns => TileData::Columns(aggregate(&facts, &tile.config(), &lookup)),
                TileKind::Number => TileData::Number(aggregate(&facts, &tile.config(), &lookup)),
                TileKind::Trend => TileData::Trend(trend(&facts, key.today)),
            });
        }
        let data = Rc::new(data);
        self.dash.cache = Some((key, data.clone()));
        data
    }

    /// Write the name typed on the page.
    pub(crate) fn commit_dashboard_name(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.dash.name_of else { return };
        let typed = self.dash.name.read(cx).text().to_string();
        self.rename_dashboard(id, &typed, cx);
        // Show what was kept (an empty name is refused).
        self.dash.name_of = None;
        cx.notify();
    }
}
