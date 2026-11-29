//! Saving and validating captures: window-id screen capture fallback, rescale, blank detection.
//!
//! Owns: `capture` (screencapture fallback), `window_number`, `rescale`, `is_blank`.
//! Not allowed: touching the app state.
use super::Args;
use gpui::Window;

#[cfg(target_os = "macos")]
pub(super) fn window_number(window: &Window) -> Option<u32> {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let h = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(h) = h.as_raw() else {
        return None;
    };
    let view = h.ns_view.as_ptr() as *mut AnyObject;
    unsafe {
        let win: *mut AnyObject = msg_send![view, window];
        if win.is_null() {
            return None;
        }
        let n: isize = msg_send![win, windowNumber];
        Some(n as u32)
    }
}
#[cfg(not(target_os = "macos"))]
pub(super) fn window_number(_: &Window) -> Option<u32> {
    None
}

pub(super) fn capture(args: &Args, id: Option<u32>) -> bool {
    use std::process::Command;
    let by_id = id.map(|n| {
        Command::new("screencapture")
            .args(["-x", "-o", "-l", &n.to_string(), &args.out])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    });
    if by_id == Some(true) && !is_blank(&args.out) {
        return true;
    }
    eprintln!(
        "window capture failed or blank (Screen Recording permission?); falling back to region capture"
    );
    let r = format!("80,60,{},{}", args.size.0, args.size.1);
    let ok = Command::new("screencapture")
        .args(["-x", "-R", &r, &args.out])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    ok && !is_blank(&args.out)
}

/// Resample a native-scale render to `logical x scale` pixels (no-op when already equal).
pub(crate) fn rescale(path: &str, native_w: u32, logical_w: f32, scale: f32) -> bool {
    let want_w = (logical_w * scale).round() as u32;
    if native_w == want_w {
        return true;
    }
    eprintln!("native width {native_w}px, resampling to {want_w}px (scale {scale})");
    std::process::Command::new("magick")
        .args([
            path,
            "-filter",
            "Lanczos",
            "-resize",
            &format!("{want_w}x"),
            path,
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// A capture where every pixel is identical is a failed capture.
pub fn is_blank(path: &str) -> bool {
    let out = std::process::Command::new("magick")
        .args([path, "-format", "%[fx:standard_deviation]", "info:"])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .trim()
            .parse::<f64>()
            .map_or(true, |v| v < 1e-6),
        _ => true,
    }
}
