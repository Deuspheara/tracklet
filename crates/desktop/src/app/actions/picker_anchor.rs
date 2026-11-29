//! Where a property picker hangs: its chip in the create modal, its row of the detail rail, or
//! the cursor row of the list.
//! Owns: `Tracklet::picker_target`. Entry points: called by `picker.rs` and the popover view.
use crate::app::{PickerKind, Tracklet};
use gpui::App;

impl Tracklet {
    /// What a picker is anchored to (re-resolved every frame): its invoking chip (create modal),
    /// the property row of the detail rail, or the cursor row of the list. The popover primitive
    /// flips and fits it inside the window.
    pub(crate) fn picker_target(
        &self,
        kind: &PickerKind,
        for_create: bool,
        cx: &App,
    ) -> Option<(ui::Target, ui::Align)> {
        if for_create {
            let key = match kind {
                PickerKind::Due => "chip-due",
                PickerKind::Estimate => "chip-estimate",
                PickerKind::Recurrence => "chip-repeat",
                PickerKind::Parent => "chip-parent",
                PickerKind::Template => "chip-template",
                PickerKind::TemplateScope => "chip-scope",
                PickerKind::Status => "chip-status",
                PickerKind::Priority => "chip-priority",
                PickerKind::Assignee => "chip-assignee",
                PickerKind::Label => "chip-labels",
                _ => "chip-more",
            };
            return ui::bounds_of(cx, key).map(|b| (b.into(), ui::Align::Start));
        }
        // The switcher hangs under the page name in the breadcrumbs, when it is there.
        if let PickerKind::GoTo(go) = kind {
            return (self.switch_target() == Some(*go) && self.detail.is_none())
                .then(|| ui::bounds_of(cx, crate::app::SWITCH_CRUMB))
                .flatten()
                .map(|b| (b.into(), ui::Align::Start));
        }
        if let Some(b) = self.list_ui.picker_anchor {
            return Some((b.into(), ui::Align::Start));
        }
        if self.detail.is_some() {
            return Self::detail_picker_target(kind, cx);
        }
        let pos = *self.issue_pos.get(self.cursor)?;
        let b = self.list_state.bounds_for_item(pos)?;
        // Status glyph sits ~100px into the row (after priority + id); keep the popover under it.
        let dx = match kind {
            PickerKind::Status => gpui::px(120.),
            _ => gpui::px(90.),
        };
        let at = gpui::Bounds {
            origin: gpui::point(b.left() + dx, b.top()),
            size: gpui::size(gpui::px(0.), b.size.height),
        };
        Some((at.into(), ui::Align::Start))
    }
    /// Under the property row of the detail rail, right-aligned so the popover stays on screen;
    /// kinds without a rail row hang under the relation button or the top bar.
    fn detail_picker_target(kind: &PickerKind, cx: &App) -> Option<(ui::Target, ui::Align)> {
        let key = match kind {
            PickerKind::Status => "prop-status",
            PickerKind::Priority => "prop-priority",
            PickerKind::Assignee => "prop-assignee",
            PickerKind::Delegate => "prop-delegate",
            PickerKind::Label => "prop-labels",
            PickerKind::Project => "prop-project",
            PickerKind::Cycle => "prop-cycle",
            PickerKind::Milestone => "prop-milestone",
            PickerKind::Due => "prop-due",
            PickerKind::Estimate => "prop-estimate",
            PickerKind::Parent => "prop-parent",
            PickerKind::Team => "prop-team",
            PickerKind::RelationType | PickerKind::Relation(_) => "add-relation",
            PickerKind::Template
            | PickerKind::TemplateScope
            | PickerKind::Recurrence
            | PickerKind::Reminder
            | PickerKind::GoTo(_) => "issue-more",
            PickerKind::Agent => "issue-agent",
        };
        let b = ui::bounds_of(cx, key).or_else(|| ui::bounds_of(cx, "issue-more"))?;
        Some((b.into(), ui::Align::End))
    }
}
