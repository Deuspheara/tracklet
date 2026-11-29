//! macOS font smoothing, off by default: it thickens glyphs, so that light text on a dark page
//! reads a weight heavier than it is and small letters close up (the dot of an "i" joins its
//! stem). GPUI imitates it when it asks for it, and leaves it on in its glyph bitmaps even when
//! it does not.
//! Entry point: `off_by_default`, first thing in `main`: CoreGraphics reads the value once. It
//! stores `AppleFontSmoothing` in the application's own preferences, the one place CoreGraphics
//! looks (a registered or volatile default changes nothing). A value already there, the user's or
//! the system's, wins: `defaults write dev.tracklet.desktop AppleFontSmoothing -int 1` turns
//! smoothing back on.

pub fn off_by_default() {
    #[cfg(target_os = "macos")]
    {
        use objc2::msg_send;
        use objc2::runtime::{AnyClass, AnyObject};

        let (Some(defaults), Some(string)) =
            (AnyClass::get(c"NSUserDefaults"), AnyClass::get(c"NSString"))
        else {
            return;
        };
        // SAFETY: `NSUserDefaults` may be used from any thread; both objects come from the class
        // asked just above and are autoreleased or shared.
        unsafe {
            let standard: *mut AnyObject = msg_send![defaults, standardUserDefaults];
            let key: *mut AnyObject =
                msg_send![string, stringWithUTF8String: c"AppleFontSmoothing".as_ptr()];
            if standard.is_null() || key.is_null() {
                return;
            }
            let chosen: *mut AnyObject = msg_send![standard, objectForKey: key];
            if chosen.is_null() {
                let _: () = msg_send![standard, setInteger: 0isize, forKey: key];
            }
        }
    }
}
