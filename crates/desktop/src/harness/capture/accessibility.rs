//! What macOS itself reads from a window (the tree VoiceOver walks): the check that the roles,
//! names and states of our controls reach the system, not only GPUI. `--capture <png>
//! --accessibility <file>` writes it, offscreen. Asking for the children switches accessibility
//! on, so ask, let a frame render, and ask again.
//!
//! An offscreen window is not the key window, so macOS reports no focused element: the element a
//! screen reader would be on comes from the tree GPUI sent (`reader_focus`).
//!
//! Owns: `system_tree`, `reader_focus`. Not allowed: touching the app state.
use gpui::Window;

/// `reader on: <role> "<name>"`: the highlighted row of an open menu, else what has the keyboard.
pub(super) fn reader_focus(window: &Window) -> Option<String> {
    let tree: serde_json::Value = serde_json::from_str(&window.debug_a11y_tree_json()?).ok()?;
    let id = tree["active_descendant_focus"]
        .as_str()
        .or_else(|| tree["gpui_focus"].as_str())?;
    let node = &tree["nodes"][id]["aria"];
    let name = node["label"].as_str().unwrap_or_default();
    Some(format!("reader on: {} \"{name}\"", node["role"].as_str()?))
}

/// One line per element, indented by depth: role, name, then value, `disabled` and `focused` (the
/// element a screen reader is on) when present.
#[cfg(target_os = "macos")]
pub(super) fn system_tree(window: &Window) -> Vec<String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let mut lines = Vec::new();
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return lines;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return lines;
    };
    // SAFETY: the view of a live window, used on the main thread that owns it.
    unsafe {
        let view: *mut objc2::runtime::AnyObject = handle.ns_view.as_ptr().cast();
        let window: *mut objc2::runtime::AnyObject = objc2::msg_send![view, window];
        // AccessKit answers on the window's content view, which holds GPUI's view.
        if !window.is_null() {
            walk(objc2::msg_send![window, contentView], 0, &mut lines);
        }
    }
    lines
}

#[cfg(target_os = "macos")]
unsafe fn walk(element: *mut objc2::runtime::AnyObject, depth: usize, lines: &mut Vec<String>) {
    use objc2::runtime::AnyObject;
    use objc2::{msg_send, sel};
    // SAFETY (all messages): each is sent only to an object that says it answers it.
    unsafe {
        let answers =
            |what: objc2::runtime::Sel| -> bool { msg_send![element, respondsToSelector: what] };
        if element.is_null() || depth > 40 {
            return;
        }
        let text = |object: *mut AnyObject| -> String {
            if object.is_null() {
                return String::new();
            }
            let described: *mut AnyObject = msg_send![object, description];
            let bytes: *const std::ffi::c_char = msg_send![described, UTF8String];
            if bytes.is_null() {
                return String::new();
            }
            std::ffi::CStr::from_ptr(bytes)
                .to_string_lossy()
                .into_owned()
        };
        if depth > 0 && answers(sel!(accessibilityRole)) {
            let role: *mut AnyObject = msg_send![element, accessibilityRole];
            let mut name = String::new();
            if answers(sel!(accessibilityTitle)) {
                name = text(msg_send![element, accessibilityTitle]);
            }
            if name.is_empty() && answers(sel!(accessibilityLabel)) {
                name = text(msg_send![element, accessibilityLabel]);
            }
            let mut line = format!("{}{} \"{name}\"", "  ".repeat(depth - 1), text(role));
            if answers(sel!(accessibilityValue)) {
                let value = text(msg_send![element, accessibilityValue]);
                if !value.is_empty() {
                    line.push_str(&format!(" value={value}"));
                }
            }
            if answers(sel!(isAccessibilityEnabled)) {
                let enabled: bool = msg_send![element, isAccessibilityEnabled];
                if !enabled {
                    line.push_str(" disabled");
                }
            }
            if answers(sel!(isAccessibilityFocused)) {
                let focused: bool = msg_send![element, isAccessibilityFocused];
                if focused {
                    line.push_str(" focused");
                }
            }
            lines.push(line);
        }
        if answers(sel!(accessibilityChildren)) {
            let children: *mut AnyObject = msg_send![element, accessibilityChildren];
            if !children.is_null() {
                let count: usize = msg_send![children, count];
                for i in 0..count {
                    let child: *mut AnyObject = msg_send![children, objectAtIndex: i];
                    walk(child, depth + 1, lines);
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn system_tree(_: &Window) -> Vec<String> {
    Vec::new()
}
