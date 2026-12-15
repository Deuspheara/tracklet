//! The desktop side of `platform`: the real file system, tokio and SQLite.
use std::path::Path;
use std::sync::OnceLock;
use uuid::Uuid;

/// The file system.
pub mod fs {
    pub use std::fs::*;
    use std::path::{Path, PathBuf};

    pub fn is_file(path: &Path) -> bool {
        path.is_file()
    }

    /// The entries of `dir`.
    pub fn list(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
        Ok(read_dir(dir)?.flatten().map(|e| e.path()).collect())
    }
}

/// Where network requests run.
pub type Io = tokio::runtime::Handle;
/// The runtime of the account endpoints, which work from gpui's executor.
pub type ApiRuntime = tokio::runtime::Runtime;
/// The local database of one workspace, and a cloneable handle to it.
pub type Store = store_sqlite::SqliteStore;
pub type StoreHandle = store_sqlite::SqliteHandle;

pub fn api_runtime() -> &'static ApiRuntime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("tracklet-api")
            .enable_all()
            .build()
            .expect("api runtime")
    })
}

pub async fn open_store(path: &Path, workspace: Uuid) -> Result<Store, String> {
    Store::open(path, workspace).map_err(|e| e.to_string())
}

/// The server named by the environment.
pub fn configured_server() -> Option<String> {
    let url = std::env::var("TRACKLET_URL").ok()?;
    Some(crate::services::server_url::secured(url))
}

/// The file system, for background tasks.
pub use tokio::fs as async_fs;

/// The link to hand to someone for `tracklet://` link `link`: the desktop shares it as it is.
pub fn share_link(link: String) -> String {
    link
}

/// `text` as typed or pasted by someone, in the `tracklet://` form the app reads.
pub fn incoming_link(text: &str) -> String {
    text.to_string()
}

/// The browser keeps an opened invitation across its tabs; the desktop's queue is enough.
pub fn forget_invite() {}

/// Whether the person is looking at the app.
pub fn focused(cx: &gpui::App) -> bool {
    cx.active_window().is_some()
}

/// The system asks by itself when the first banner is shown.
pub fn ask_notification_permission() {}

/// Whether shortcuts are the Mac's.
pub fn is_mac() -> bool {
    cfg!(target_os = "macos")
}

/// Whether the app is used by touch.
pub fn touch_screen() -> bool {
    false
}

/// The languages the user reads, preferred first, as tags such as `fr-FR`.
#[cfg(target_os = "macos")]
pub fn preferred_languages() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages()
        .iter()
        .map(|language| language.to_string())
        .collect()
}

/// The language of the shell's locale, `fr_FR.UTF-8` read as `fr-FR`.
#[cfg(not(target_os = "macos"))]
pub fn preferred_languages() -> Vec<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
        .map(|v| v.split('.').next().unwrap_or_default().replace('_', "-"))
        .into_iter()
        .collect()
}

/// How far ahead of UTC (ms) the user's clock is at the instant `at` (ms).
#[cfg(target_os = "macos")]
pub fn utc_offset_ms(at: i64) -> i64 {
    use objc2_foundation::{NSDate, NSTimeZone};
    let date = NSDate::dateWithTimeIntervalSince1970(at as f64 / 1000.);
    NSTimeZone::localTimeZone().secondsFromGMTForDate(&date) as i64 * 1000
}

/// Only the Mac app reads the time zone; other native builds count in UTC.
#[cfg(not(target_os = "macos"))]
pub fn utc_offset_ms(_at: i64) -> i64 {
    0
}
