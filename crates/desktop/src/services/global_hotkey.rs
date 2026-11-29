//! A system-wide shortcut (⌃⌥N) that starts a new issue while another app is in front, through
//! the macOS hot key call (it needs no Accessibility permission). Off until the user turns it on,
//! and only ever registered by the real app: `install` is called when its window opens, so tests,
//! captures and benchmarks cannot take a shortcut from the machine.
//!
//! Owns: `install`, `set_enabled`, `SHORTCUT`.
//! Entry points: `boot::open_main_window` (install), the preference (set_enabled).
//! Depends on: `open_requests` (the press queues a compose request).
use super::open_requests::Opener;

/// The shortcut as the settings page writes it.
pub const SHORTCUT: &str = "⌃⌥N";

#[cfg(target_os = "macos")]
mod mac {
    use super::Opener;
    use std::cell::RefCell;
    use std::ffi::c_void;

    /// `'keyb'`, the class of keyboard events.
    const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    /// `kEventHotKeyPressed`.
    const PRESSED: u32 = 5;
    /// `controlKey | optionKey`.
    const CONTROL_OPTION: u32 = 0x1000 | 0x0800;
    /// `kVK_ANSI_N`: the key right of B, whatever the layout writes on it.
    const KEY_N: u32 = 0x2d;

    #[repr(C)]
    struct EventType {
        class: u32,
        kind: u32,
    }

    #[repr(C)]
    struct HotKeyId {
        signature: u32,
        id: u32,
    }

    type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(
            target: *mut c_void,
            handler: Handler,
            count: usize,
            types: *const EventType,
            data: *mut c_void,
            installed: *mut *mut c_void,
        ) -> i32;
        fn RegisterEventHotKey(
            key: u32,
            modifiers: u32,
            id: HotKeyId,
            target: *mut c_void,
            options: u32,
            registered: *mut *mut c_void,
        ) -> i32;
        fn UnregisterEventHotKey(registered: *mut c_void) -> i32;
    }

    #[derive(Default)]
    struct State {
        opener: Option<Opener>,
        /// The handler is installed once; the key comes and goes with the preference.
        handling: bool,
        key: Option<*mut c_void>,
    }

    thread_local! {
        // Carbon delivers on the main thread, which is also where gpui calls from.
        static STATE: RefCell<State> = RefCell::default();
    }

    extern "C" fn pressed(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> i32 {
        STATE.with(|s| {
            if let Ok(s) = s.try_borrow()
                && let Some(opener) = &s.opener
            {
                opener.compose();
            }
        });
        0
    }

    pub(super) fn install(opener: Opener) {
        STATE.with(|s| s.borrow_mut().opener = Some(opener));
    }

    /// Register or release the key. False when the system refused (another app holds it).
    pub(super) fn set_enabled(on: bool) -> bool {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if s.opener.is_none() {
                return true;
            }
            if !on {
                if let Some(key) = s.key.take() {
                    // SAFETY: `key` came from `RegisterEventHotKey` and is released once.
                    unsafe { UnregisterEventHotKey(key) };
                }
                return true;
            }
            if s.key.is_some() {
                return true;
            }
            // SAFETY: called on the main thread with the app running. The handler is a plain
            // function that lives as long as the process, `types` is read during the call only,
            // and both out pointers are valid.
            unsafe {
                let target = GetApplicationEventTarget();
                if !s.handling {
                    let types = [EventType {
                        class: KEYBOARD,
                        kind: PRESSED,
                    }];
                    let mut installed = std::ptr::null_mut();
                    let status = InstallEventHandler(
                        target,
                        pressed,
                        types.len(),
                        types.as_ptr(),
                        std::ptr::null_mut(),
                        &mut installed,
                    );
                    if status != 0 {
                        return false;
                    }
                    s.handling = true;
                }
                let id = HotKeyId {
                    signature: u32::from_be_bytes(*b"trkl"),
                    id: 1,
                };
                let mut key = std::ptr::null_mut();
                if RegisterEventHotKey(KEY_N, CONTROL_OPTION, id, target, 0, &mut key) != 0 {
                    return false;
                }
                s.key = Some(key);
            }
            true
        })
    }
}

/// Let presses reach the app through `opener`.
pub fn install(opener: Opener) {
    #[cfg(target_os = "macos")]
    mac::install(opener);
    #[cfg(not(target_os = "macos"))]
    let _ = opener;
}

/// Turn the shortcut on or off. False when the system refused it.
pub fn set_enabled(on: bool) -> bool {
    #[cfg(target_os = "macos")]
    return mac::set_enabled(on);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = on;
        false
    }
}
