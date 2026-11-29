//! What assistive technology is told about a field: a text field (single or multi line) called by
//! its `named` name, else its placeholder, with its text, caret and selection; it can be focused
//! and its text set.
//! Owns: `TextInput::accessible` (wraps the field's root element), `TextInput::named`.
use super::a11y_text::A11yTextRuns;
use super::*;
use gpui::{AccessibleAction, Div, Role, Stateful, accesskit};
use gpui_base::{ObservedElement, TestSupportExt as _};

impl TextInput {
    /// What a screen reader calls the field (default: its placeholder).
    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// `root`, the field's element, with its accessibility node. Call before `track_focus`.
    pub(super) fn accessible(
        &self,
        root: Div,
        cx: &mut Context<Self>,
    ) -> ObservedElement<Stateful<Div>> {
        let role = if self.multiline {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
        let name = self
            .name
            .clone()
            .unwrap_or_else(|| self.placeholder.clone());
        let (text, range) = (self.content.clone(), self.selected_range.clone());
        let reversed = self.selection_reversed;
        let (entity, focus) = (cx.entity(), self.focus_handle.clone());
        root.id(("text-input", cx.entity_id()))
            .role(role)
            .aria_label(name)
            .aria_placeholder(self.placeholder.clone())
            .aria_value(self.content.clone())
            // Called only while assistive technology reads the window.
            .a11y_synthetic_children(move |builder| {
                let (anchor, head) = if reversed {
                    (range.end, range.start)
                } else {
                    (range.start, range.end)
                };
                if let Some(runs) =
                    A11yTextRuns::capture(&text, Some((anchor, head)), 1.0, |_| None)
                {
                    runs.push(builder);
                }
            })
            .on_a11y_action(AccessibleAction::Focus, move |_, window, cx| {
                window.focus(&focus, cx)
            })
            .on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
                let Some(accesskit::ActionData::Value(value)) = data else {
                    return;
                };
                entity.update(cx, |input, cx| {
                    // As typed over the whole text, so hosts hear about the change.
                    let all = input.content.encode_utf16().count();
                    input.replace_text_in_range(Some(0..all), value, window, cx);
                });
            })
            .test_support()
    }
}
