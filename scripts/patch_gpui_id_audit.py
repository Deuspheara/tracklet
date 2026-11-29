#!/usr/bin/env python3
"""Patch a *copy* of gpui-pre so it reports element ids painted twice in one frame.

Used only by scripts/check_element_ids.sh. Usage: patch_gpui_id_audit.py <gpui-pre copy>.
Fails loudly when the upstream source no longer matches (after a GPUI upgrade).
"""
import pathlib
import sys


def patch(path, anchor, replacement):
    text = path.read_text()
    if replacement in text:
        return
    if text.count(anchor) != 1:
        sys.exit(f"patch_gpui_id_audit: anchor not found exactly once in {path.name}: {anchor!r}")
    path.write_text(text.replace(anchor, replacement))


root = pathlib.Path(sys.argv[1])
element = root / "src" / "element.rs"
window = root / "src" / "window.rs"

patch(
    element,
    """                window.next_frame.dispatch_tree.set_active_node(node_id);
                self.element.paint(
""",
    """                if let Some(id) = global_id.as_ref()
                    && !ID_AUDIT.with(|seen| seen.borrow_mut().insert(id.clone()))
                    && let Ok(report) = std::env::var("GPUI_ID_AUDIT")
                {
                    use std::io::Write as _;
                    let at = self
                        .element
                        .source_location()
                        .map(|l| format!("{}:{}", l.file(), l.line()))
                        .unwrap_or_default();
                    let line = format!("{id} @ {at}\\n");
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(report)
                    {
                        let _ = file.write_all(line.as_bytes());
                    }
                }

                window.next_frame.dispatch_tree.set_active_node(node_id);
                self.element.paint(
""",
)
patch(
    element,
    """trait ElementObject {""",
    """thread_local! {
    /// Element ids painted in the current frame (duplicate id audit).
    pub(crate) static ID_AUDIT: std::cell::RefCell<std::collections::HashSet<GlobalElementId>> =
        Default::default();
}

trait ElementObject {""",
)
patch(
    window,
    """        self.invalidator.set_phase(DrawPhase::Paint);
        root_element.paint(self, cx);
""",
    """        self.invalidator.set_phase(DrawPhase::Paint);
        crate::element::ID_AUDIT.with(|seen| seen.borrow_mut().clear());
        root_element.paint(self, cx);
""",
)
# Clickable elements that say nothing to assistive technology: no role or no name, and not
# marked as deliberately silent (`ui::Pressable::silent`).
div = root / "src" / "elements" / "div.rs"
patch(
    div,
    """        if let Some(element_state) = element_state {
            if !click_listeners.is_empty()
                || !aux_click_listeners.is_empty()
                || drag_listener.is_some()
            {
""",
    """        #[cfg(debug_assertions)]
        if !click_listeners.is_empty()
            && (self.override_role.is_none() || self.aria.label.is_none())
            && self.aria.author_id.as_ref().is_none_or(|id| id.as_ref() != "silent")
            && let Ok(report) = std::env::var("GPUI_ROLE_AUDIT")
        {
            use std::io::Write as _;
            if let Some(at) = self.source_location()
                && let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(report)
            {
                let what = if self.override_role.is_none() { "role" } else { "name" };
                let line = format!("{}:{} {what}\\n", at.file(), at.line());
                let _ = file.write_all(line.as_bytes());
            }
        }

        if let Some(element_state) = element_state {
            if !click_listeners.is_empty()
                || !aux_click_listeners.is_empty()
                || drag_listener.is_some()
            {
""",
)
