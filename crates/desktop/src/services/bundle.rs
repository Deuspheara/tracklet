//! Whether this process runs from a macOS app bundle (`Tracklet.app`) or as a plain binary.
//!
//! Owns: `is_bundled`, `is_bundle_executable`. Entry points: `is_bundled` (notification delivery,
//! `boot`). Why it matters: `UNUserNotificationCenter` aborts a process without a bundle.
//! Not allowed: gpui, state access.
use std::path::Path;

/// True for `<name>.app/Contents/MacOS/<executable>`.
pub fn is_bundle_executable(exe: &Path) -> bool {
    let mut up = exe.ancestors().skip(1);
    let macos = up.next().and_then(Path::file_name);
    let contents = up.next().and_then(Path::file_name);
    let app = up.next().and_then(Path::extension);
    macos.is_some_and(|n| n == "MacOS")
        && contents.is_some_and(|n| n == "Contents")
        && app.is_some_and(|e| e == "app")
}

/// True when the running executable sits inside an app bundle (macOS only).
pub fn is_bundled() -> bool {
    cfg!(target_os = "macos") && std::env::current_exe().is_ok_and(|exe| is_bundle_executable(&exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_bundle_layout_counts() {
        let yes = |p: &str| is_bundle_executable(Path::new(p));
        assert!(yes(
            "/Users/x/Applications/Tracklet.app/Contents/MacOS/tracklet"
        ));
        assert!(!yes("/repo/target/release/tracklet"));
        assert!(!yes("/repo/Tracklet.app/tracklet"));
        assert!(!yes("/repo/Tracklet/Contents/MacOS/tracklet"));
        assert!(!yes("tracklet"));
        assert!(!is_bundled(), "test binaries are never bundled");
    }
}
