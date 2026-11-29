//! Sidebar scene parity: per-ref favourites, hidden rows, inbox badge style and the synced footer.
//!
//! Owns: `apply_scene` (sets prefs and sync status on a fresh `Tracklet` for a Studio scene).
//! Entry points: `fixtures::apply_scene` (called by the capture window).
//! Not allowed: imported by screens (dev/test only).
use crate::app::Tracklet;
use crate::screens::settings::SideFav;

fn fav(
    name: &str,
    icon: &str,
    depth: u8,
    folder: bool,
    suffix: &str,
    color: Option<u32>,
) -> SideFav {
    SideFav {
        name: name.into(),
        icon: icon.into(),
        depth,
        folder,
        suffix: suffix.into(),
        color,
    }
}

fn realtime() -> SideFav {
    fav(
        "Live occupancy board",
        "mail",
        0,
        false,
        "P.",
        Some(0xf2c94c),
    )
}

/// Make the sidebar of a fresh `Tracklet` match the reference scene `name` (no-op for `default`).
pub fn apply_scene(t: &mut Tracklet, name: &str) {
    if name == "default" || name.starts_with("states-") || name.starts_with("settings-") {
        return;
    }
    let p = &mut t.settings.prefs;
    let nova = fav("Harbormap", "lightbulb", 0, false, "", None);
    if name.starts_with("create") {
        p.sidebar_favorites = Some(vec![]);
        p.sidebar_hidden = vec!["members".into(), "initiatives".into()];
    } else if name.starts_with("detail-") {
        p.sidebar_favorites = Some(vec![realtime()]);
        p.sidebar_hidden = vec!["members".into(), "initiatives".into()];
    } else if name.starts_with("inbox-")
        || name.starts_with("my-issues")
        || name.starts_with("search-")
        || name == "help-panel"
    {
        let folder = fav("Overview", "folder-kanban", 0, true, "", None);
        let mut child = nova;
        child.depth = 1;
        p.sidebar_favorites = Some(vec![folder, child, realtime()]);
        p.inbox_badge_dot = true;
    } else {
        p.sidebar_favorites = Some(vec![nova, realtime()]);
        p.sidebar_hidden = vec!["members".into()];
    }
    t.status.conn = Some(sync_client::Conn::Live);
}
