//! Dashboards and their charts as data: the stored tiles, and the issues each one counts.
//!
//! Owns: `Tile`, `TileKind`, `TileScope`, `DashboardRow`, `dashboard_rows`, `dashboard_row`,
//! `default_tiles`, `tile_issue_ids`. A tile this build cannot read (written by a newer one) is
//! not drawn, and editing the others keeps it.
//! Not allowed: rendering or mutation.
use super::insights::{Config, Dimension, Measure};
use super::{Filter, Lookup};
use crate::i18n;
use model::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as J;
use sync_client::ClientCore;
use uuid::Uuid;

/// What a tile draws.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum TileKind {
    /// One column per value of a property.
    Columns,
    /// Created and completed over time.
    Trend,
    /// One large figure.
    Number,
}

impl TileKind {
    pub const ALL: [TileKind; 3] = [TileKind::Columns, TileKind::Trend, TileKind::Number];
    pub fn name(self) -> &'static str {
        match self {
            TileKind::Columns => i18n::t(i18n::MAC_DASHBOARDS_COLUMNS),
            TileKind::Trend => i18n::t(i18n::MAC_DASHBOARDS_OVER_TIME),
            TileKind::Number => i18n::t(i18n::MAC_DASHBOARDS_NUMBER),
        }
    }
}

/// Which issues a tile counts.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum TileScope {
    All,
    Team(Uuid),
    Project(Uuid),
    /// Those a saved view lists.
    View(Uuid),
}

impl TileScope {
    pub fn name(self, l: &Lookup) -> String {
        let gone = || i18n::t(i18n::MAC_DASHBOARDS_SOMETHING_REMOVED).to_string();
        match self {
            TileScope::All => i18n::t(i18n::MAC_DASHBOARDS_ALL_ISSUES).into(),
            TileScope::Team(t) => l.team(t).map_or_else(gone, |t| t.name.clone()),
            TileScope::Project(p) => l
                .projects
                .iter()
                .find(|x| x.id == p)
                .map_or_else(gone, |p| p.name.clone()),
            TileScope::View(v) => l
                .views
                .iter()
                .find(|x| x.0 == v)
                .map_or_else(gone, |v| v.1.clone()),
        }
    }
}

/// One chart of a dashboard.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Tile {
    pub kind: TileKind,
    pub scope: TileScope,
    pub measure: Measure,
    pub slice: Dimension,
    #[serde(default)]
    pub segment: Option<Dimension>,
}

impl Default for Tile {
    fn default() -> Self {
        Tile {
            kind: TileKind::Columns,
            scope: TileScope::All,
            measure: Measure::Count,
            slice: Dimension::Status,
            segment: None,
        }
    }
}

impl Tile {
    pub fn config(&self) -> Config {
        Config {
            measure: self.measure,
            slice: self.slice,
            segment: self.segment,
        }
    }

    /// What the tile shows, in words.
    pub fn title(&self, l: &Lookup) -> String {
        let scope = self.scope.name(l);
        let what = match self.kind {
            TileKind::Columns => i18n::fill(
                &i18n::fill(
                    i18n::t(i18n::MAC_DASHBOARDS_TITLE_BY),
                    "measure",
                    self.measure.name(),
                ),
                "dimension",
                self.slice.name().to_lowercase(),
            ),
            TileKind::Trend => i18n::t(i18n::MAC_DASHBOARDS_CREATED_AND_COMPLETED).into(),
            TileKind::Number => self.measure.name().into(),
        };
        format!("{what} \u{b7} {scope}")
    }
}

/// The charts a new dashboard starts with.
pub fn default_tiles() -> Vec<Tile> {
    let base = Tile::default();
    vec![
        base.clone(),
        Tile {
            kind: TileKind::Trend,
            ..base.clone()
        },
        Tile {
            slice: Dimension::Assignee,
            segment: Some(Dimension::Status),
            ..base.clone()
        },
        Tile {
            slice: Dimension::Priority,
            ..base
        },
    ]
}

/// One dashboard.
#[derive(Clone, Debug)]
pub struct DashboardRow {
    pub id: Uuid,
    pub name: String,
    pub creator: Uuid,
    /// The stored tiles as they are, readable or not.
    pub raw: Vec<J>,
}

impl DashboardRow {
    fn read(r: &Row) -> DashboardRow {
        DashboardRow {
            id: r.id,
            name: r.str("name").into(),
            creator: r.id_field("creator_id").unwrap_or_default(),
            raw: serde_json::from_str(r.str("tiles")).unwrap_or_default(),
        }
    }

    /// The tiles this build can draw, each with its place among the stored ones.
    pub fn tiles(&self) -> Vec<(usize, Tile)> {
        self.raw
            .iter()
            .enumerate()
            .filter_map(|(i, v)| Some((i, Tile::deserialize(v).ok()?)))
            .collect()
    }
}

pub fn dashboard_row(core: &ClientCore, id: Uuid) -> Option<DashboardRow> {
    core.pool
        .get(ModelKind::Dashboard, id)
        .map(DashboardRow::read)
}

/// Every dashboard, by name.
pub fn dashboard_rows(core: &ClientCore) -> Vec<DashboardRow> {
    let mut v: Vec<DashboardRow> = core
        .pool
        .all(ModelKind::Dashboard)
        .map(DashboardRow::read)
        .collect();
    v.sort_by_cached_key(|d| (d.name.to_lowercase(), d.id));
    v
}

/// The issues a tile of `scope` counts: not archived, and not waiting in triage.
pub fn tile_issue_ids(core: &ClientCore, l: &Lookup, scope: TileScope, today: i64) -> Vec<Uuid> {
    let view = match scope {
        TileScope::View(v) => {
            let Some(found) = l.views.iter().find(|x| x.0 == v) else {
                return vec![];
            };
            let team = core
                .pool
                .get(ModelKind::View, v)
                .and_then(|r| r.id_field("team_id"));
            Some((Filter::from_json(&found.2).prepared(), team))
        }
        _ => None,
    };
    let mut ids: Vec<Uuid> = core
        .pool
        .all(ModelKind::Issue)
        .filter(|r| r.get("archived_at").is_none_or(Value::is_null))
        .filter(|r| !l.waiting(r.id))
        .filter(|r| match scope {
            TileScope::All => true,
            TileScope::Team(t) => r.id_field("team_id") == Some(t),
            TileScope::Project(p) => r.id_field("project_id") == Some(p),
            TileScope::View(_) => view.as_ref().is_some_and(|(filter, team)| {
                team.is_none_or(|t| r.id_field("team_id") == Some(t)) && filter.matches(r, l, today)
            }),
        })
        .map(|r| r.id)
        .collect();
    ids.sort();
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tiles_round_trip_and_unknown_ones_are_kept_aside() {
        let tiles = default_tiles();
        let mut raw: Vec<J> = tiles.iter().map(|t| json!(t)).collect();
        raw.insert(1, json!({"kind": "heatmap", "scope": "all"}));
        let row = DashboardRow {
            id: Uuid::nil(),
            name: "d".into(),
            creator: Uuid::nil(),
            raw,
        };
        let read = row.tiles();
        assert_eq!(read.iter().map(|t| t.0).collect::<Vec<_>>(), [0, 2, 3, 4]);
        assert_eq!(read.iter().map(|t| t.1.clone()).collect::<Vec<_>>(), tiles);
    }
}
