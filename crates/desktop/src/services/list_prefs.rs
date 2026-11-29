//! Persisted layout of the issue lists and boards: collapsed groups per view, hidden and collapsed
//! board columns.
//!
//! Owns: `ListPrefs` (one small JSON file next to `window.json`, keyed by workspace), `load` / `save`.
//! Entry points: `load`, `save`, `load_from`, `save_to`.
//! Depends on: `services::window_state` (profile directory), `serde`. Not allowed: gpui, rendering.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Names collected per view (route key) or per team.
pub type PerView = BTreeMap<String, BTreeSet<String>>;

/// What one workspace remembers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct ListPrefs {
    /// Route key -> collapsed group slugs of its list.
    pub folded: PerView,
    /// Team id -> hidden board column slugs.
    pub hidden: PerView,
    /// Team id -> collapsed board column slugs.
    pub narrow: PerView,
    /// Team id -> this person's display options for a team that has a default (JSON).
    pub displays: std::collections::BTreeMap<String, String>,
}

/// Add (`on`) or remove `name` under `view`, dropping empty entries; true when it changed.
pub fn set_in(map: &mut PerView, view: &str, name: &str, on: bool) -> bool {
    if on {
        return map
            .entry(view.to_string())
            .or_default()
            .insert(name.to_string());
    }
    let Some(set) = map.get_mut(view) else {
        return false;
    };
    let had = set.remove(name);
    if set.is_empty() {
        map.remove(view);
    }
    had
}

/// Whether `name` is listed under `view`.
pub fn is_in(map: &PerView, view: &str, name: &str) -> bool {
    map.get(view).is_some_and(|s| s.contains(name))
}

/// `~/.config/tracklet/<profile>/lists.json`.
pub fn path() -> Option<PathBuf> {
    super::window_state::path().map(|p| p.with_file_name("lists.json"))
}

type File = BTreeMap<String, ListPrefs>;

fn read(p: &Path) -> File {
    crate::platform::fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// The preferences of workspace `ws` (defaults when the file is missing or unreadable).
pub fn load_from(p: &Path, ws: Uuid) -> ListPrefs {
    read(p).remove(&ws.to_string()).unwrap_or_default()
}

/// Write the preferences of `ws`, keeping the other workspaces (temp file + rename).
pub fn save_to(p: &Path, ws: Uuid, prefs: &ListPrefs) {
    let mut all = read(p);
    all.insert(ws.to_string(), prefs.clone());
    let Ok(bytes) = serde_json::to_vec(&all) else {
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

/// [`load_from`] the profile's file.
pub fn load(ws: Uuid) -> ListPrefs {
    path().map(|p| load_from(&p, ws)).unwrap_or_default()
}

/// [`save_to`] the profile's file.
pub fn save(ws: Uuid, prefs: &ListPrefs) {
    if let Some(p) = path() {
        save_to(&p, ws, prefs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_prefs_round_trip_per_workspace() {
        let dir = std::env::temp_dir().join(format!("tracklet-lists-{}", Uuid::now_v7()));
        let p = dir.join("lists.json");
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        assert_eq!(load_from(&p, a), ListPrefs::default());
        let mut prefs = ListPrefs::default();
        assert!(set_in(&mut prefs.folded, "team:x", "status:1", true));
        assert!(!set_in(&mut prefs.folded, "team:x", "status:1", true));
        set_in(&mut prefs.hidden, "x", "state:y", true);
        save_to(&p, a, &prefs);
        save_to(&p, b, &ListPrefs::default());
        assert_eq!(load_from(&p, a), prefs);
        assert!(is_in(&prefs.folded, "team:x", "status:1"));
        assert!(set_in(&mut prefs.folded, "team:x", "status:1", false));
        assert!(prefs.folded.is_empty(), "empty entries are dropped");
        let _ = crate::platform::fs::remove_dir_all(dir);
    }
}
