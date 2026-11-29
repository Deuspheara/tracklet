//! What assistive technology is told about lists of choices that a screen draws itself (pickers,
//! the command menu, the filter and context menus): the list, its rows, the row under the cursor.
//! Props: the element, its name, and the row's states. Draws nothing.
//! Entry points: `list_box` / `list_option` (a list filtered by a text field), `menu_entry` (a
//! row of a menu whose panel holds the keyboard: `AnchoredPopover::semantics`), `observed` (an
//! element with nothing to say, typed like those that have), `button_semantics` and
//! `disclosure_semantics`, `Pressable` (a clickable element a screen draws itself).
//! A list under a text field cannot announce its highlighted row: GPUI points assistive technology
//! at a row only from a focused ancestor, and there the field has the keyboard (ADR 0019).
use super::dialog_card::Observed;
use gpui::prelude::*;
use gpui::{Div, Role, SharedString, Stateful, Toggled};
use gpui_base::TestSupportExt as _;

/// The list called `name`.
pub fn list_box(list: Stateful<Div>, name: impl Into<SharedString>) -> Observed<Stateful<Div>> {
    list.role(Role::ListBox)
        .aria_label(name.into())
        .test_support()
}

/// A row of a [`list_box`]: `highlighted` is the cursor's, `chosen` says whether it is on (`None`
/// when rows are not chosen, as commands are).
pub fn list_option(
    row: Stateful<Div>,
    name: impl Into<SharedString>,
    highlighted: bool,
    chosen: Option<bool>,
) -> Observed<Stateful<Div>> {
    row.role(Role::ListBoxOption)
        .aria_label(name.into())
        .aria_selected(highlighted)
        .when_some(chosen, |d, on| d.aria_toggled(Toggled::from(on)))
        .test_support()
}

/// `el` as it is: the same type as its siblings that are given a role.
pub fn observed(el: Stateful<Div>) -> Observed<Stateful<Div>> {
    el.test_support()
}

/// A row of a menu called `name`; `cursor` marks the one to announce (one per frame), `checked`
/// makes it a check box.
pub fn menu_entry(
    row: Stateful<Div>,
    name: impl Into<SharedString>,
    cursor: bool,
    checked: Option<bool>,
) -> Observed<Stateful<Div>> {
    let role = match checked {
        Some(_) => Role::MenuItemCheckBox,
        None => Role::MenuItem,
    };
    row.role(role)
        .aria_label(name.into())
        .when_some(checked, |d, on| d.aria_toggled(Toggled::from(on)))
        .when(cursor, |d| d.aria_active_descendant())
        .test_support()
}

/// `el`, which does something when clicked, read as a button called `name`.
pub fn button_semantics(
    el: Stateful<Div>,
    name: impl Into<SharedString>,
) -> Observed<Stateful<Div>> {
    el.role(Role::Button).aria_label(name.into()).test_support()
}

/// A [`button_semantics`] that opens and closes a section.
pub fn disclosure_semantics(
    el: Stateful<Div>,
    name: impl Into<SharedString>,
    open: bool,
) -> Observed<Stateful<Div>> {
    el.role(Role::Button)
        .aria_label(name.into())
        .aria_expanded(open)
        .test_support()
}

/// What a screen says about an element it makes clickable itself. Every clickable element has a
/// role and a name (or says it is `silent`): `scripts/check_element_ids.sh` fails otherwise.
pub trait Pressable: StatefulInteractiveElement + Sized {
    /// A button called `name`.
    fn pressable(self, name: impl Into<SharedString>) -> Self {
        self.role(Role::Button).aria_label(name.into())
    }
    /// A button called `name` that is the chosen one, or not (a tab, a row under the cursor).
    fn pressable_selected(self, name: impl Into<SharedString>, selected: bool) -> Self {
        self.pressable(name).aria_selected(selected)
    }
    /// A button called `name` that is on or off.
    fn pressable_toggled(self, name: impl Into<SharedString>, on: bool) -> Self {
        self.pressable(name).aria_toggled(Toggled::from(on))
    }
    /// Deliberately not read: a pointer shortcut for something read and reached elsewhere.
    fn silent(self) -> Self {
        self.accessibility_id("silent")
    }
}

impl<T: StatefulInteractiveElement> Pressable for T {}
