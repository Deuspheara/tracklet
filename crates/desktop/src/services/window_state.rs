//! Persisted shell state: window bounds, sidebar, last route, per-route list memory, favourites.
//!
//! Owns: `WindowState` (one tiny JSON file per profile under the app config dir), `RouteMemory`,
//! `SavedTab`, `Favorite`, `WorkspaceState`, `WinBounds`, `load` / `save` and the sanity clamps.
//! Entry points: `load` (synchronous, read once before the first paint), `save` (atomic write).
//! Depends on: `serde`, `dirs`. Not allowed: gpui types, rendering, network.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Sidebar width limits and default (px).
pub const SIDEBAR_MIN: f32 = 200.;
pub const SIDEBAR_MAX: f32 = 360.;
pub const SIDEBAR_DEFAULT: f32 = 244.;
/// Limits and default of the properties rail of the detail pages (px).
pub const RAIL_MIN: f32 = 220.;
pub const RAIL_MAX: f32 = 440.;
pub const RAIL_DEFAULT: f32 = 244.;

/// Smallest window the layouts are designed for (logical px); restore and boot clamp to it.
pub const MIN_WINDOW_W: f32 = 960.;
pub const MIN_WINDOW_H: f32 = 600.;

/// What a list view remembers between visits: filters, cursor row and scroll offset.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct RouteMemory {
    /// `Filter::to_json` of the view's filters (empty = none).
    pub filter: String,
    pub cursor: usize,
    /// Logical scroll top: list item index plus the pixel offset inside that item.
    pub scroll_item: usize,
    pub scroll_px: f32,
    /// Unsaved chips and display options of a saved view (`data::view_json`, empty = none).
    pub view_draft: String,
}

/// A starred issue / project / view / cycle (`kind` is one of `issue|project|view|cycle`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub kind: String,
    pub id: Uuid,
}

/// Window rectangle in logical pixels.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct WinBounds {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub maximized: bool,
}

/// A pinned tab: its page and the issue open on it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SavedTab {
    /// `route_key` of the view.
    pub route: String,
    pub detail: Option<Uuid>,
}

/// State that belongs to one workspace (ids are only meaningful inside it).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct WorkspaceState {
    /// `route_key` of the last visited view.
    pub last_route: String,
    pub last_detail: Option<Uuid>,
    pub routes: BTreeMap<String, RouteMemory>,
    pub favorites: Vec<Favorite>,
    /// Once the user starred or unstarred anything the favourites list is authoritative.
    pub favorites_touched: bool,
    /// Sidebar sections / team folders the user collapsed.
    pub collapsed: Vec<String>,
    /// Team folders the user opened (closed is a folder's default unless it is in use).
    pub opened: Vec<String>,
    /// `DisplayOpts` as JSON.
    pub display: String,
    /// Teams whose issues were last shown as a board.
    pub board_teams: Vec<Uuid>,
    /// My issues, projects and cycles last shown as a board.
    pub board_pages: Vec<String>,
    pub pinned_tabs: Vec<SavedTab>,
}

/// The whole file.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WindowState {
    pub bounds: Option<WinBounds>,
    pub sidebar_w: f32,
    pub sidebar_collapsed: bool,
    pub rail_w: f32,
    pub workspaces: BTreeMap<String, WorkspaceState>,
}

impl Default for WindowState {
    fn default() -> Self {
        WindowState {
            bounds: None,
            sidebar_w: SIDEBAR_DEFAULT,
            sidebar_collapsed: false,
            rail_w: RAIL_DEFAULT,
            workspaces: BTreeMap::new(),
        }
    }
}

impl WindowState {
    /// Clamp values that a hand-edited or old file could get wrong.
    pub fn sanitized(mut self) -> Self {
        self.sidebar_w = if self.sidebar_w.is_finite() {
            self.sidebar_w.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
        } else {
            SIDEBAR_DEFAULT
        };
        self.rail_w = if self.rail_w.is_finite() {
            self.rail_w.clamp(RAIL_MIN, RAIL_MAX)
        } else {
            RAIL_DEFAULT
        };
        self.bounds = match self.bounds {
            Some(b) if b.w.is_finite() && b.h.is_finite() && b.x.is_finite() && b.y.is_finite() => {
                Some(WinBounds {
                    w: b.w.max(MIN_WINDOW_W),
                    h: b.h.max(MIN_WINDOW_H),
                    ..b
                })
            }
            _ => None,
        };
        self
    }

    /// The state of one workspace, created on first use.
    pub fn workspace_mut(&mut self, ws: Uuid) -> &mut WorkspaceState {
        self.workspaces.entry(ws.to_string()).or_default()
    }
}

/// `TRACKLET_PROFILE` separates profiles (same variable as the session file).
fn profile() -> String {
    std::env::var("TRACKLET_PROFILE").unwrap_or_else(|_| "default".into())
}

/// `~/.config/tracklet/<profile>/window.json`.
pub fn path() -> Option<PathBuf> {
    super::paths::config_root().map(|d| d.join(profile()).join("window.json"))
}

/// The recent searches, next to the profiles.
pub fn recent_searches_path() -> Option<PathBuf> {
    super::paths::config_root().map(|d| d.join("recent_searches.json"))
}

/// Forget what was typed and is kept outside the account's databases: the recent searches file
/// `recent`, and the filter text and unsaved view chips of every workspace in the window state
/// file `window`. The rest of the window state stays.
pub fn forget_typed_text(recent: &Path, window: &Path) {
    let _ = crate::platform::fs::remove_file(recent);
    let mut state = load_from(window);
    let routes = state
        .workspaces
        .values_mut()
        .flat_map(|w| w.routes.values_mut());
    let mut changed = false;
    for memory in routes {
        changed |= !memory.filter.is_empty() || !memory.view_draft.is_empty();
        memory.filter.clear();
        memory.view_draft.clear();
    }
    // Nothing typed (or no file): leave it as it is.
    if changed {
        save_to(window, &state);
    }
}

/// Read the file once (a few hundred bytes); a missing or corrupt file gives the defaults.
pub fn load() -> WindowState {
    path().map(|p| load_from(&p)).unwrap_or_default()
}

/// [`load`] from an explicit path.
pub fn load_from(p: &Path) -> WindowState {
    crate::platform::fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice::<WindowState>(&b).ok())
        .unwrap_or_default()
        .sanitized()
}

/// Write the file atomically (temp file + rename) so a crash never leaves half a file.
pub fn save(s: &WindowState) {
    if let Some(p) = path() {
        save_to(&p, s);
    }
}

/// [`save`] to an explicit path.
pub fn save_to(p: &Path, s: &WindowState) {
    let Ok(bytes) = serde_json::to_vec(s) else {
        return;
    };
    if let Some(d) = p.parent() {
        let _ = crate::platform::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    if crate::platform::fs::write(&tmp, bytes).is_ok() {
        let _ = crate::platform::fs::rename(&tmp, p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> WindowState {
        let ws = Uuid::from_u128(7);
        let mut s = WindowState {
            bounds: Some(WinBounds {
                x: 10.,
                y: 20.,
                w: 1200.,
                h: 800.,
                maximized: false,
            }),
            sidebar_w: 300.,
            sidebar_collapsed: true,
            ..Default::default()
        };
        let w = s.workspace_mut(ws);
        w.last_route = "team:abc".into();
        w.routes.insert(
            "team:abc".into(),
            RouteMemory {
                filter: "{}".into(),
                cursor: 4,
                scroll_item: 12,
                scroll_px: 8.5,
                view_draft: String::new(),
            },
        );
        w.favorites.push(Favorite {
            kind: "project".into(),
            id: Uuid::from_u128(9),
        });
        w.favorites_touched = true;
        w.collapsed.push("try".into());
        s
    }

    #[test]
    fn round_trip_keeps_everything() {
        let s = sample();
        let json = serde_json::to_string(&s).unwrap();
        let back: WindowState = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn file_round_trip_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("tracklet-ws-{}", Uuid::now_v7()));
        let p = dir.join("window.json");
        assert_eq!(load_from(&p), WindowState::default());
        save_to(&p, &sample());
        assert_eq!(load_from(&p), sample());
        let _ = crate::platform::fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_or_partial_files_fall_back_to_defaults() {
        let d: WindowState = serde_json::from_str("{\"sidebar_collapsed\":true}").unwrap();
        assert!(d.sidebar_collapsed);
        assert_eq!(d.sidebar_w, SIDEBAR_DEFAULT);
        let dir = std::env::temp_dir().join(format!("tracklet-ws-{}", Uuid::now_v7()));
        crate::platform::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("window.json");
        crate::platform::fs::write(&p, b"not json").unwrap();
        assert_eq!(load_from(&p), WindowState::default());
        let _ = crate::platform::fs::remove_dir_all(dir);
    }

    #[test]
    fn sanitized_clamps_sidebar_and_raises_tiny_bounds_to_the_minimum() {
        let mut s = sample();
        s.sidebar_w = 900.;
        s.bounds = Some(WinBounds {
            x: 0.,
            y: 0.,
            w: 10.,
            h: 10.,
            maximized: false,
        });
        let s = s.sanitized();
        assert_eq!(s.sidebar_w, SIDEBAR_MAX);
        let b = s.bounds.unwrap();
        assert_eq!((b.w, b.h), (MIN_WINDOW_W, MIN_WINDOW_H));
        let mut bad = sample();
        bad.bounds = Some(WinBounds {
            x: f32::NAN,
            ..bad.bounds.unwrap()
        });
        assert!(bad.sanitized().bounds.is_none());
    }

    #[test]
    fn typed_text_is_forgotten_and_the_layout_stays() {
        let dir = std::env::temp_dir().join(format!("tracklet-typed-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let (recent, window) = (dir.join("recent_searches.json"), dir.join("window.json"));
        std::fs::write(&recent, r#"["salary review"]"#).unwrap();
        let mut state = sample();
        for ws in [Uuid::from_u128(7), Uuid::from_u128(8)] {
            let routes = &mut state.workspace_mut(ws).routes;
            let memory = routes.entry("my".into()).or_default();
            memory.filter = "typed filter".into();
            memory.view_draft = "unsaved chips".into();
            memory.cursor = 3;
        }
        save_to(&window, &state);

        forget_typed_text(&recent, &window);

        assert!(!recent.exists());
        let after = load_from(&window);
        assert_eq!(
            (after.bounds, after.sidebar_w),
            (state.bounds, state.sidebar_w)
        );
        assert_eq!(after.workspaces.len(), state.workspaces.len());
        for workspace in after.workspaces.values() {
            for memory in workspace.routes.values() {
                assert_eq!(
                    (memory.filter.as_str(), memory.view_draft.as_str()),
                    ("", "")
                );
            }
        }
        assert_eq!(
            after.workspaces[&Uuid::from_u128(8).to_string()].routes["my"].cursor,
            3
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
