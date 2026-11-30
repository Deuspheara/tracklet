//! Updates of the installed Mac app, through Sparkle: it reads the feed named in `Info.plist`,
//! checks the signature of what it downloads, replaces the app and starts it again, with its own
//! windows. `scripts/bundle.sh` puts `Sparkle.framework` in a release bundle and it is loaded
//! while the app runs, so a build without it simply has no updates (docs/mac-release.md).
//!
//! Owns: `framework_path`, `start`, `available`, `check_now`.
//! Entry points: `boot::open_main_window` (start and the menu item), `main` (`--updater-check`).
//! Not allowed: gpui, state access.
use std::path::{Path, PathBuf};

/// Where a bundle keeps Sparkle, for its executable in `Contents/MacOS`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn framework_path(exe: &Path) -> Option<PathBuf> {
    if !super::bundle::is_bundle_executable(exe) {
        return None;
    }
    Some(exe.parent()?.parent()?.join("Frameworks/Sparkle.framework"))
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::msg_send;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSBundle, NSError, NSString};
    use std::cell::RefCell;

    thread_local! {
        // Sparkle works on the main thread, which is also where gpui calls from.
        static CONTROLLER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    pub(super) fn start() -> Result<(), String> {
        if available() {
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let path = super::framework_path(&exe)
            .filter(|p| p.is_dir())
            .ok_or("this build has no Sparkle.framework")?;
        let path = NSString::from_str(&path.to_string_lossy());
        let bundle =
            NSBundle::bundleWithPath(&path).ok_or("Sparkle.framework is not a framework")?;
        // SAFETY: loads the framework that was signed into this app with it.
        if !unsafe { bundle.load() } {
            return Err("Sparkle.framework could not be loaded".into());
        }
        let class = AnyClass::get(c"SPUStandardUpdaterController")
            .ok_or("Sparkle has no SPUStandardUpdaterController")?;
        // SAFETY: the signatures are those of Sparkle 2's headers; both delegates may be nil.
        let controller: Option<Retained<AnyObject>> = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class, alloc];
            msg_send![
                alloc,
                initWithStartingUpdater: false,
                updaterDelegate: None::<&AnyObject>,
                userDriverDelegate: None::<&AnyObject>,
            ]
        };
        let controller = controller.ok_or("Sparkle gave no updater")?;
        // Started here rather than by the initialiser, which would answer a wrong setting with
        // an alert instead of an error.
        // SAFETY: `updater` is the controller's property; `startUpdater:` fills the error.
        let started: Result<(), Retained<NSError>> = unsafe {
            let updater: Retained<AnyObject> = msg_send![&*controller, updater];
            msg_send![&*updater, startUpdater: _]
        };
        started.map_err(|e| e.localizedDescription().to_string())?;
        CONTROLLER.with_borrow_mut(|c| *c = Some(controller));
        Ok(())
    }

    pub(super) fn available() -> bool {
        CONTROLLER.with_borrow(Option::is_some)
    }

    pub(super) fn check_now() {
        // Cloned first: Sparkle's window may run the loop that calls back into this module.
        let controller = CONTROLLER.with_borrow(Clone::clone);
        if let Some(controller) = controller {
            // SAFETY: an action method of the controller, which takes any sender or nil.
            let _: () = unsafe { msg_send![&*controller, checkForUpdates: None::<&AnyObject>] };
        }
    }
}

/// Load Sparkle and begin its scheduled checks. Call on the main thread; the error says why this
/// build has no updates.
pub fn start() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return mac::start();
    #[cfg(not(target_os = "macos"))]
    Err("updates are for the Mac app".into())
}

/// Whether `start` succeeded.
pub fn available() -> bool {
    #[cfg(target_os = "macos")]
    return mac::available();
    #[cfg(not(target_os = "macos"))]
    false
}

/// "Check for Updates…": Sparkle says what it found.
pub fn check_now() {
    #[cfg(target_os = "macos")]
    mac::check_now();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bundle_has_a_framework() {
        let exe = Path::new("/Applications/Tracklet.app/Contents/MacOS/tracklet");
        assert_eq!(
            framework_path(exe),
            Some(PathBuf::from(
                "/Applications/Tracklet.app/Contents/Frameworks/Sparkle.framework"
            ))
        );
        assert_eq!(
            framework_path(Path::new("/repo/target/release/tracklet")),
            None
        );
        assert!(start().is_err(), "test binaries are never bundled");
        assert!(!available());
    }
}
