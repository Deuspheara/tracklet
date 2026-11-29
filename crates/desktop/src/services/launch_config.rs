//! Launch settings for an app started from Finder, where shell environment variables are absent:
//! `<config dir>/tracklet/launch.json` (`~/Library/Application Support/tracklet/launch.json`),
//! read by the app bundle only.
//!
//! Owns: `LaunchConfig`, `path`, `missing_vars`, `apply`. Each field stands in for one
//! `TRACKLET_*` variable; a variable that is set in the environment always wins.
//! Entry points: `apply` (called by `main` before any thread exists).
//! Not allowed: gpui, app state.
use serde::Deserialize;
use std::path::PathBuf;

/// The file format. Unknown keys are an error, so a typo does not pass silently.
#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct LaunchConfig {
    /// Server base URL (`TRACKLET_URL`).
    pub server: Option<String>,
    /// Separate session, preferences and local database (`TRACKLET_PROFILE`).
    pub profile: Option<String>,
    /// Workspace slug to open (`TRACKLET_WORKSPACE`).
    pub workspace: Option<String>,
    /// Development sign-in without a code, only on `DEV_AUTH` servers (`TRACKLET_EMAIL`).
    pub email: Option<String>,
    /// `TRACKLET_ESTIMATE_SCALE`.
    pub estimate_scale: Option<String>,
    /// `TRACKLET_BRANCH_PATTERN`.
    pub branch_pattern: Option<String>,
}

/// Where the file lives.
pub fn path() -> Option<PathBuf> {
    super::paths::config_root().map(|d| d.join("launch.json"))
}

/// The variables `json` provides that `is_set` says are missing, with their values.
pub fn missing_vars(
    json: &str,
    is_set: impl Fn(&str) -> bool,
) -> Result<Vec<(&'static str, String)>, serde_json::Error> {
    let c: LaunchConfig = serde_json::from_str(json)?;
    let server = c.server.map(|s| s.trim().trim_end_matches('/').to_string());
    // The profile is a directory name under the config and data directories.
    let profile = c.profile.filter(|p| !p.contains(['/', '\\']) && p != "..");
    Ok([
        ("TRACKLET_URL", server),
        ("TRACKLET_PROFILE", profile),
        ("TRACKLET_WORKSPACE", c.workspace),
        ("TRACKLET_EMAIL", c.email),
        ("TRACKLET_ESTIMATE_SCALE", c.estimate_scale),
        ("TRACKLET_BRANCH_PATTERN", c.branch_pattern),
    ]
    .into_iter()
    .filter_map(|(k, v)| Some((k, v?)))
    .filter(|(k, v)| !v.is_empty() && !v.contains('\0') && !is_set(k))
    .collect())
}

/// Export the file's settings as environment variables for the rest of the process.
///
/// # Safety
/// No other thread may exist: this writes the process environment (`std::env::set_var`).
pub unsafe fn apply() {
    let Some(p) = path() else { return };
    let Ok(json) = std::fs::read_to_string(&p) else {
        return;
    };
    match missing_vars(&json, |k| std::env::var_os(k).is_some()) {
        Ok(vars) => {
            for (k, v) in vars {
                // SAFETY: single-threaded, guaranteed by the caller.
                unsafe { std::env::set_var(k, v) };
            }
        }
        Err(e) => eprintln!("{}: ignored: {e}", p.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_fills_only_unset_variables() {
        let json = r#"{"server":"https://t.example/ ","profile":"work","workspace":""}"#;
        let v = missing_vars(json, |k| k == "TRACKLET_PROFILE").unwrap();
        assert_eq!(v, vec![("TRACKLET_URL", "https://t.example".to_string())]);
        let v = missing_vars(json, |_| false).unwrap();
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn bad_files_and_profiles_are_refused() {
        assert!(missing_vars("{", |_| false).is_err());
        assert!(missing_vars(r#"{"sever":"x"}"#, |_| false).is_err());
        for p in ["../x", "a/b", ".."] {
            let json = format!(r#"{{"profile":"{p}"}}"#);
            assert!(missing_vars(&json, |_| false).unwrap().is_empty(), "{p}");
        }
    }
}
