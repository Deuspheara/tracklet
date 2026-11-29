//! Say something through the screen reader without moving it: a toast, a finished job. Nothing
//! happens when no screen reader listens, off the main thread (tests), or outside macOS.
//! GPUI has no live region, so this posts the system's announcement itself. It also speaks the
//! highlighted choice of a list whose keyboard stays in a text field (a picker, the command menu),
//! which the screen reader cannot follow by itself (ADR 0019).
//! Entry points: `announce`, `announce_choice`, `forget_choice`.
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// What each list last had said about its highlighted choice.
    static CHOICES: RefCell<HashMap<&'static str, String>> = RefCell::default();
}

/// Say the choice the list `slot` now highlights: nothing while it stays the same.
pub fn announce_choice(slot: &'static str, message: &str) {
    let new = CHOICES.with(|c| {
        let mut c = c.borrow_mut();
        let changed = c.get(slot).is_none_or(|said| said != message);
        if changed {
            c.insert(slot, message.to_string());
        }
        changed
    });
    if new {
        announce(message);
    }
}

/// The list `slot` closed: its first choice is said again the next time.
pub fn forget_choice(slot: &'static str) {
    CHOICES.with(|c| c.borrow_mut().remove(slot));
}

/// What the list `slot` last said (tests run where nothing is spoken).
#[cfg(any(test, feature = "test-support"))]
pub fn said_choice(slot: &str) -> Option<String> {
    CHOICES.with(|c| c.borrow().get(slot).cloned())
}

/// Ask VoiceOver to read `message`.
pub fn announce(message: &str) {
    #[cfg(target_os = "macos")]
    macos::announce(message);
    #[cfg(not(target_os = "macos"))]
    let _ = message;
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::{msg_send, sel};
    use std::ffi::CString;

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        static NSAccessibilityAnnouncementRequestedNotification: *const AnyObject;
        static NSAccessibilityAnnouncementKey: *const AnyObject;
        static NSAccessibilityPriorityKey: *const AnyObject;
        fn NSAccessibilityPostNotificationWithUserInfo(
            element: *const AnyObject,
            notification: *const AnyObject,
            info: *const AnyObject,
        );
    }

    /// `NSAccessibilityPriorityHigh`: read even while the reader is speaking something less.
    const HIGH: isize = 90;

    pub(super) fn announce(message: &str) {
        let Ok(message) = CString::new(message) else {
            return;
        };
        let (Some(thread), Some(app), Some(string), Some(number), Some(dictionary)) = (
            AnyClass::get(c"NSThread"),
            AnyClass::get(c"NSApplication"),
            AnyClass::get(c"NSString"),
            AnyClass::get(c"NSNumber"),
            AnyClass::get(c"NSMutableDictionary"),
        ) else {
            return;
        };
        // SAFETY: AppKit is used on the main thread only (checked first); every object comes from
        // the class asked just above and is autoreleased by it.
        unsafe {
            let main: Bool = msg_send![thread, isMainThread];
            if !main.as_bool() {
                return;
            }
            let shared: *mut AnyObject = msg_send![app, sharedApplication];
            if shared.is_null() || !msg_send![shared, respondsToSelector: sel!(mainWindow)] {
                return;
            }
            let window: *mut AnyObject = msg_send![shared, mainWindow];
            let element = if window.is_null() { shared } else { window };
            let text: *mut AnyObject = msg_send![string, stringWithUTF8String: message.as_ptr()];
            let priority: *mut AnyObject = msg_send![number, numberWithInteger: HIGH];
            let info: *mut AnyObject = msg_send![dictionary, dictionary];
            if text.is_null() || priority.is_null() || info.is_null() {
                return;
            }
            let _: () = msg_send![info, setObject: text, forKey: NSAccessibilityAnnouncementKey];
            let _: () = msg_send![info, setObject: priority, forKey: NSAccessibilityPriorityKey];
            NSAccessibilityPostNotificationWithUserInfo(
                element,
                NSAccessibilityAnnouncementRequestedNotification,
                info,
            );
        }
    }
}
