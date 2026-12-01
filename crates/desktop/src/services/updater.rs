//! Updates of the installed Mac app, through Sparkle: it reads the feed named in `Info.plist`,
//! checks the signature of what it downloads, replaces the app and starts it again, with its own
//! windows. `scripts/bundle.sh` puts `Sparkle.framework` in a release bundle and it is loaded
//! while the app runs, so a build without it simply has no updates (docs/mac-release.md).
//! Betas are entries of the same feed on its `beta` channel, offered to those who follow them.
//!
//! Owns: `framework_path`, `start`, `available`, `check_now`, `follow_betas`, `is_beta`.
//! Entry points: `boot::open_main_window` (start and the menu item), `main` (`--updater-check`),
//! the Preferences page (`follow_betas`).
//! Not allowed: gpui, state access.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Read by Sparkle each time it looks at the feed.
static BETAS: AtomicBool = AtomicBool::new(false);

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
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::{ClassType, define_class, msg_send};
    use objc2_foundation::{NSBundle, NSError, NSObject, NSSet, NSString};
    use std::cell::RefCell;
    use std::sync::atomic::Ordering;

    define_class!(
        // SAFETY: NSObject asks nothing of its subclasses, and this one keeps no state.
        #[unsafe(super(NSObject))]
        #[name = "TrackletUpdaterDelegate"]
        pub(super) struct Delegate;

        impl Delegate {
            /// Of `SPUUpdaterDelegate`: the channels offered besides the default one.
            #[unsafe(method_id(allowedChannelsForUpdater:))]
            fn allowed_channels(&self, _updater: Option<&AnyObject>) -> Retained<NSSet<NSString>> {
                if super::BETAS.load(Ordering::Relaxed) {
                    NSSet::from_retained_slice(&[NSString::from_str("beta")])
                } else {
                    NSSet::new()
                }
            }
        }
    );

    impl Delegate {
        pub(super) fn new() -> Retained<Self> {
            // SAFETY: `new` of an NSObject subclass without instance variables.
            unsafe { msg_send![Self::class(), new] }
        }
    }

    thread_local! {
        // Sparkle works on the main thread, which is also where gpui calls from. The delegate
        // is kept beside the controller, which holds it weakly.
        static CONTROLLER: RefCell<Option<(Retained<AnyObject>, Retained<Delegate>)>> =
            const { RefCell::new(None) };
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
        let delegate = Delegate::new();
        // SAFETY: the signatures are those of Sparkle 2's headers; the updater's delegate
        // answers one of its optional methods, and the other delegate may be nil.
        let controller: Option<Retained<AnyObject>> = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class, alloc];
            msg_send![
                alloc,
                initWithStartingUpdater: false,
                updaterDelegate: &*delegate,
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
        CONTROLLER.with_borrow_mut(|c| *c = Some((controller, delegate)));
        Ok(())
    }

    pub(super) fn available() -> bool {
        CONTROLLER.with_borrow(Option::is_some)
    }

    pub(super) fn check_now() {
        // Cloned first: Sparkle's window may run the loop that calls back into this module.
        let controller = CONTROLLER.with_borrow(|c| c.as_ref().map(|(c, _)| c.clone()));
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

/// Whether to be offered the betas, from the next look at the feed on.
pub fn follow_betas(on: bool) {
    BETAS.store(on, Ordering::Relaxed);
}

/// Whether this build is itself a beta: it follows them unless told otherwise.
pub fn is_beta(version: &str) -> bool {
    version.contains("-beta.")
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

    #[test]
    fn a_beta_says_so_in_its_version() {
        assert!(is_beta("0.2.0-beta.1"));
        assert!(!is_beta("0.2.0"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn sparkle_is_told_of_the_beta_channel_only_when_followed() {
        use objc2::msg_send;
        use objc2::rc::Retained;
        use objc2::runtime::AnyObject;
        use objc2_foundation::{NSSet, NSString};
        let delegate = mac::Delegate::new();
        let channels = || -> Retained<NSSet<NSString>> {
            // SAFETY: the method the delegate declares, which ignores its argument.
            unsafe { msg_send![&*delegate, allowedChannelsForUpdater: None::<&AnyObject>] }
        };
        follow_betas(false);
        assert_eq!(channels().count(), 0);
        follow_betas(true);
        assert!(channels().containsObject(&NSString::from_str("beta")));
        follow_betas(false);
    }
}
