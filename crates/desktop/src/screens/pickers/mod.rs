//! Property picker overlay (assignee, status, priority, label, project, ...).
//!
//! Owns: `Tracklet::render_picker_overlay`.
//! Entry points: `picker_overlay` (called from `root_view`).
//! Depends on: `rows`, `popover`, `shared::modal`.
mod date;
mod popover;
mod rows;

use super::*;

impl Tracklet {
    /// Picker overlay.
    pub(crate) fn render_picker_overlay(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // Pickers opened from the create modal render on top of it.
        if self.picker.as_ref().is_some_and(|p| p.for_create) && self.create.is_some() {
            return self.render_create_overlay(cx);
        }
        self.render_picker_popover(cx)
    }
}
