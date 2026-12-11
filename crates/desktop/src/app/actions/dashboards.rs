//! Dashboard mutations: make, rename, delete, and the charts of one.
//!
//! Owns: `Tracklet::{dashboards, dashboard, create_dashboard, rename_dashboard,
//! delete_dashboard, add_tile, change_tile, remove_tile, move_tile}`.
//! Entry points: the dashboard pages and the command menu.
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::data::{
    DashboardRow, Tile, View, dashboard_row, dashboard_rows, default_tiles, display_now_ms,
};
use crate::i18n;
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use serde_json::{Value as J, json};
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    pub(crate) fn dashboards(&self) -> Vec<DashboardRow> {
        self.sync.read(dashboard_rows)
    }

    pub(crate) fn dashboard(&self, id: Uuid) -> Option<DashboardRow> {
        self.sync.read(|c| dashboard_row(c, id))
    }

    /// A dashboard with the starting charts, opened.
    pub(crate) fn create_dashboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.sync.with_core(|c| c.new_id());
        let tiles: Vec<J> = default_tiles().iter().map(|t| json!(t)).collect();
        let row = Dashboard {
            id,
            name: "New dashboard".into(),
            tiles: J::Array(tiles).to_string(),
            creator_id: self.me,
            created_at: display_now_ms(),
        };
        let op = Op::Insert {
            model: ModelKind::Dashboard,
            id,
            fields: row.to_fields(),
        };
        self.mutate(vec![op], cx);
        self.set_view(View::Dashboard(id), window, cx);
    }

    fn write_dashboard(&mut self, id: Uuid, field: &str, value: String, cx: &mut Context<Self>) {
        let mut fields = Fields::new();
        fields.insert(field.into(), Value::Str(value));
        let op = Op::Update {
            model: ModelKind::Dashboard,
            id,
            fields,
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }

    /// A new name; an empty one keeps the old.
    pub(crate) fn rename_dashboard(&mut self, id: Uuid, name: &str, cx: &mut Context<Self>) {
        let name: String = name.trim().chars().take(MAX_NAME).collect();
        if !name.is_empty() && self.dashboard(id).is_some_and(|d| d.name != name) {
            self.write_dashboard(id, "name", name, cx);
        }
    }

    /// Delete, with Undo; the page of it leaves for the list.
    pub(crate) fn delete_dashboard(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = self.dashboard(id) else { return };
        let op = Op::Delete {
            model: ModelKind::Dashboard,
            id,
        };
        self.mutate_with_undo_toast(
            vec![op],
            i18n::fill(i18n::t(i18n::MAC_DASHBOARDS_DELETED), "name", &d.name),
            cx,
        );
        if self.view == View::Dashboard(id) {
            self.set_view(View::Dashboards, window, cx);
        }
    }

    /// Change the stored tiles of a dashboard.
    fn edit_tiles(&mut self, id: Uuid, change: impl FnOnce(&mut Vec<J>), cx: &mut Context<Self>) {
        let Some(d) = self.dashboard(id) else { return };
        let mut tiles = d.raw.clone();
        change(&mut tiles);
        if tiles == d.raw {
            return;
        }
        let text = J::Array(tiles).to_string();
        if text.len() > MAX_DASHBOARD_BYTES {
            let why = i18n::t(i18n::MAC_DASHBOARDS_THIS_DASHBOARD_CANNOT_HOLD_MORE_CHARTS);
            self.toasts.push((why.into(), Instant::now()));
            return cx.notify();
        }
        self.write_dashboard(id, "tiles", text, cx);
    }

    pub(crate) fn add_tile(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.edit_tiles(id, |t| t.push(json!(Tile::default())), cx);
    }

    /// Replace the tile stored at `at`.
    pub(crate) fn change_tile(&mut self, id: Uuid, at: usize, tile: Tile, cx: &mut Context<Self>) {
        self.edit_tiles(
            id,
            |t| {
                if let Some(slot) = t.get_mut(at) {
                    *slot = json!(tile);
                }
            },
            cx,
        );
    }

    pub(crate) fn remove_tile(&mut self, id: Uuid, at: usize, cx: &mut Context<Self>) {
        let remove = |t: &mut Vec<J>| {
            if at < t.len() {
                t.remove(at);
            }
        };
        self.edit_tiles(id, remove, cx);
    }

    /// Swap the tile at `at` with its neighbour before (`-1`) or after it.
    pub(crate) fn move_tile(&mut self, id: Uuid, at: usize, by: isize, cx: &mut Context<Self>) {
        let swap = |t: &mut Vec<J>| {
            if let Some(to) = at.checked_add_signed(by)
                && at < t.len()
                && to < t.len()
            {
                t.swap(at, to);
            }
        };
        self.edit_tiles(id, swap, cx);
    }
}
