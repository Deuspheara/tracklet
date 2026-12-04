//! The user directories Tracklet keeps files in, and the one switch that moves all of them to a
//! throwaway directory in tests and offscreen harness runs.
//!
//! Owns: `config_root` (session, preferences, window and list state, recent searches,
//! subscriptions, keymap, launch settings), `data_root` (local databases), `cache_root`
//! (attachment previews), `download_dir` (exports), `home` (only to hide it in crash reports).
//! Entry points: those five.
//! Invariant: this is the only file of the desktop and ui crates that asks the system for a user
//! directory (a test here enforces it), so a test or capture can never read or write a real one.
use std::path::PathBuf;
use std::sync::OnceLock;

/// The directory standing in for the user's home in tests and harness runs (`None`: a real run).
fn sandbox() -> Option<&'static PathBuf> {
    static SANDBOX: OnceLock<Option<PathBuf>> = OnceLock::new();
    SANDBOX
        .get_or_init(|| {
            (cfg!(test) || crate::cli::harness_run()).then(|| {
                std::env::temp_dir().join(format!("tracklet-sandbox-{}", std::process::id()))
            })
        })
        .as_ref()
}

/// Whether this run is a test or an offscreen harness run, which must not touch anything outside
/// its sandbox.
pub fn sandboxed() -> bool {
    sandbox().is_some()
}

fn root(kind: &str, real: fn() -> Option<PathBuf>) -> Option<PathBuf> {
    match sandbox() {
        Some(s) => Some(s.join(kind).join("tracklet")),
        None => real().map(|d| d.join("tracklet")),
    }
}

/// The directories of the system this runs on.
#[cfg(not(target_family = "wasm"))]
mod system {
    pub use dirs::{cache_dir, config_dir, data_dir, download_dir, home_dir};
}

/// A browser has no directories: these name entries of `localStorage` (see `platform::fs`).
/// There is no cache directory (previews stay in memory).
#[cfg(target_family = "wasm")]
mod system {
    use std::path::PathBuf;
    pub fn config_dir() -> Option<PathBuf> {
        Some("/browser/config".into())
    }
    pub fn data_dir() -> Option<PathBuf> {
        Some("/browser/data".into())
    }
    pub fn cache_dir() -> Option<PathBuf> {
        None
    }
    pub fn download_dir() -> Option<PathBuf> {
        Some("/browser/downloads".into())
    }
    pub fn home_dir() -> Option<PathBuf> {
        None
    }
}

/// `<config dir>/tracklet` (`~/Library/Application Support/tracklet` on macOS).
pub fn config_root() -> Option<PathBuf> {
    root("config", system::config_dir)
}

/// `<data dir>/tracklet`.
pub fn data_root() -> Option<PathBuf> {
    root("data", system::data_dir)
}

/// `<cache dir>/tracklet`.
pub fn cache_root() -> Option<PathBuf> {
    root("cache", system::cache_dir)
}

/// Where exported files go: the Downloads folder, else the temporary directory.
pub fn download_dir() -> PathBuf {
    match sandbox() {
        Some(s) => {
            let d = s.join("downloads");
            let _ = std::fs::create_dir_all(&d);
            d
        }
        None => system::download_dir().unwrap_or_else(std::env::temp_dir),
    }
}

/// The user's home folder, which crash reports replace by `~` (`crash_reports`); a made-up one
/// in the sandbox.
pub fn home() -> Option<PathBuf> {
    match sandbox() {
        Some(s) => Some(s.join("home")),
        None => system::home_dir(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Every directory the system would hand a real run.
    fn real_directories() -> Vec<PathBuf> {
        [
            dirs::config_dir(),
            dirs::data_dir(),
            dirs::cache_dir(),
            dirs::download_dir(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[test]
    fn tests_resolve_every_user_directory_inside_the_sandbox() {
        let sandbox = sandbox().expect("tests are sandboxed");
        assert!(sandbox.starts_with(std::env::temp_dir()));
        let mut seen = vec![
            config_root().unwrap(),
            data_root().unwrap(),
            cache_root().unwrap(),
            download_dir(),
            home().unwrap(),
            crate::services::crash_reports::crashes_dir().unwrap(),
        ];
        // The files the app keeps, asked the way the app asks for them.
        seen.extend(
            [
                crate::screens::settings::prefs_path(),
                crate::services::window_state::path(),
                crate::services::list_prefs::path(),
                crate::services::launch_config::path(),
                crate::keymap::user_keymap_path(),
            ]
            .map(|p| p.expect("a sandbox path")),
        );
        for p in seen {
            assert!(p.starts_with(sandbox), "{} escapes", p.display());
            for real in real_directories() {
                assert!(!p.starts_with(&real), "{} is a real path", p.display());
            }
        }
    }

    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).expect("source directory") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn no_other_source_file_asks_the_system_for_a_user_directory() {
        let desktop = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec![];
        sources(&desktop.join("src"), &mut files);
        sources(&desktop.join("../ui/src"), &mut files);
        assert!(files.len() > 100, "the walk found the sources");
        let banned = [
            "dirs::",
            "use dirs",
            "home_dir(",
            "var(\"HOME\")",
            "var_os(\"HOME\")",
            "Application Support/",
        ];
        for f in files.iter().filter(|f| !f.ends_with("services/paths.rs")) {
            let text = std::fs::read_to_string(f).expect("source file");
            for (n, line) in text.lines().enumerate() {
                let code = line.trim_start();
                if code.starts_with("//") {
                    continue;
                }
                for b in banned {
                    assert!(
                        !code.contains(b),
                        "{}:{}: `{b}` belongs in services/paths.rs",
                        f.display(),
                        n + 1
                    );
                }
            }
        }
    }
}
