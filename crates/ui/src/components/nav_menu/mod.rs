//! Keyboard-navigable popover menu: an `anchored_popover` whose rows share one cursor driven by
//! the keys and by the pointer. Every action menu of the app goes through it.
//! Props: id, name, target, panel shell, rows (`NavItem`: content, action, `label`, `keep_open`,
//! `disabled`, `current`, `choice`, `checked`, `submenu`, `shortcut`), plain children and groups, `page`
//! (submenu level), `align`, `gap`, `priority`, `max_height`, `exit`, `on_close`, `on_back`.
//! States: cursor on no row (opened by pointer), on one row (hover or keys; keyboard opening starts
//! on the current or first row), disabled rows dimmed and skipped, exiting (inert).
//! Keys while open: Up / Down (wrap), Home / End, Tab / Shift-Tab, Enter / Space, Right (submenu),
//! Left / Backspace (back), Esc (back, else close), a row's shortcut key, the `close_key` that
//! toggles the menu, type-ahead on labels.
//! Every other unmodified key is swallowed, so list shortcuts never run underneath; a modified
//! shortcut (Cmd-K ...) closes the menu and still runs.
//! Focus: the menu takes focus when it opens and hands it back to the previous element when it
//! closes, before the row action runs (so an action may move focus elsewhere).
//! Assistive technology: the panel is a menu called `name`; each row is a menu item called by its
//! `label` (check box or radio button for `checked` / `choice`), says when it is disabled or opens
//! a page, and the row under the cursor is the one announced. A closing menu says nothing.
//! Entry points: `nav_menu`, `NavItem`.
//! Not allowed: knowing about app entities; callers close their own state in `on_close` / actions.
mod state;

use super::a11y_disabled::A11yDisabled;
use super::anchored_popover::{Align, Target, anchored_popover};
use super::list_semantics::Pressable as _;
use crate::theme::theme;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, ElementId, Pixels, Role, SharedString, Stateful, Toggled, Window, px,
};
use gpui_base::TestSupportExt as _;
use state::{Row, activate, close, new_state};
use std::rc::Rc;
use std::time::Duration;

type Run = Rc<dyn Fn(&mut Window, &mut App)>;
type Wrap = Box<dyn FnOnce(Vec<AnyElement>) -> AnyElement>;

/// One selectable row.
pub struct NavItem {
    content: Stateful<Div>,
    run: Run,
    keep_open: bool,
    disabled: bool,
    current: bool,
    /// What a screen reader calls the row, and whether it is on.
    kind: Role,
    on: Option<bool>,
    submenu: bool,
    ring: bool,
    label: Option<SharedString>,
    shortcut: Option<char>,
}

impl NavItem {
    /// A row drawn as `content` (usually `menu_row(..)` plus children; no `on_click` of its own)
    /// running `run` when clicked or activated from the keyboard.
    pub fn new(content: Stateful<Div>, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        NavItem {
            content,
            run: Rc::new(run),
            keep_open: false,
            disabled: false,
            current: false,
            kind: Role::MenuItem,
            on: None,
            submenu: false,
            ring: false,
            label: None,
            shortcut: None,
        }
    }
    /// The menu stays open after activation (toggles, submenu rows).
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }
    /// Dimmed, not clickable, skipped by the cursor.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// The cursor starts here.
    pub fn current(mut self, on: bool) -> Self {
        self.current = on;
        self
    }
    /// One of a set where one is chosen (a radio button); the cursor starts on the chosen one.
    pub fn choice(mut self, on: bool) -> Self {
        self.kind = Role::MenuItemRadio;
        self.on = Some(on);
        self.current(on)
    }
    /// A setting the row turns on or off (a check box).
    pub fn checked(mut self, on: bool) -> Self {
        self.kind = Role::MenuItemCheckBox;
        self.on = Some(on);
        self
    }
    /// Opens a deeper page: Right activates it too, and the menu stays open.
    pub fn submenu(mut self) -> Self {
        self.submenu = true;
        self.keep_open = true;
        self
    }
    /// Draw the cursor as an accent border too (small chips whose fill already means "on").
    pub fn ring(mut self) -> Self {
        self.ring = true;
        self
    }
    /// The row's name: matched by type-ahead and read by assistive technology. Required.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// A single key that activates the row while the menu is open.
    pub fn shortcut(mut self, key: char) -> Self {
        self.shortcut = Some(key.to_ascii_lowercase());
        self
    }
}

enum Part {
    Item(NavItem),
    Plain(AnyElement),
    Group(Wrap, Vec<NavItem>),
}

/// A keyboard-navigable menu `id`, called `name`, anchored to `target`, drawn in `panel` (usually
/// `popover_shell(w, cx)`); add rows with `item` / `group`.
pub fn nav_menu(
    id: &'static str,
    name: impl Into<SharedString>,
    target: impl Into<Target>,
    panel: Div,
) -> NavMenu {
    NavMenu {
        id,
        name: name.into(),
        target: target.into(),
        panel,
        parts: vec![],
        page: SharedString::default(),
        align: Align::Start,
        gap: None,
        priority: 20,
        max_h: None,
        exit: crate::components::focus::ghost_exit(),
        close: None,
        back: None,
        close_key: None,
    }
}

/// See the module docs.
#[derive(IntoElement)]
pub struct NavMenu {
    id: &'static str,
    name: SharedString,
    target: Target,
    panel: Div,
    parts: Vec<Part>,
    page: SharedString,
    align: Align,
    gap: Option<Pixels>,
    priority: usize,
    max_h: Option<Pixels>,
    exit: Option<Duration>,
    close: Option<Run>,
    back: Option<Run>,
    close_key: Option<char>,
}

impl NavMenu {
    /// Add a selectable row.
    pub fn item(mut self, item: NavItem) -> Self {
        self.parts.push(Part::Item(item));
        self
    }
    /// Add rows.
    pub fn items(mut self, items: impl IntoIterator<Item = NavItem>) -> Self {
        self.parts.extend(items.into_iter().map(Part::Item));
        self
    }
    /// Add something the cursor skips (header, separator).
    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.parts.push(Part::Plain(el.into_any_element()));
        self
    }
    /// Rows laid out inside a container of their own (`wrap` receives the decorated rows).
    pub fn group<E: IntoElement>(
        mut self,
        items: Vec<NavItem>,
        wrap: impl FnOnce(Vec<AnyElement>) -> E + 'static,
    ) -> Self {
        let wrap: Wrap = Box::new(move |v| wrap(v).into_any_element());
        self.parts.push(Part::Group(wrap, items));
        self
    }
    /// Which level of a multi-page menu is showing: the cursor restarts when it changes.
    pub fn page(mut self, page: impl Into<SharedString>) -> Self {
        self.page = page.into();
        self
    }
    /// Alignment along the trigger edge (default start).
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    /// Gap to the target (default `POPOVER_GAP`).
    pub fn gap(mut self, g: Pixels) -> Self {
        self.gap = Some(g);
        self
    }
    /// Paint order among deferred layers (default 20).
    pub fn priority(mut self, p: usize) -> Self {
        self.priority = p;
        self
    }
    /// Cap the panel height; rows scroll and the cursor stays visible.
    pub fn max_height(mut self, h: Pixels) -> Self {
        self.max_h = Some(h);
        self
    }
    /// Closing: fade out over `dur`, inert.
    pub fn exit(mut self, dur: Option<Duration>) -> Self {
        self.exit = dur.or(self.exit);
        self
    }
    /// Close the owner's menu state (Esc, outside click, a modified shortcut).
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.close = Some(Rc::new(f));
        self
    }
    /// A key that closes the menu again (the shortcut that opened it).
    pub fn close_key(mut self, key: char) -> Self {
        self.close_key = Some(key.to_ascii_lowercase());
        self
    }
    /// Return to the parent page (Esc, Left, Backspace) instead of closing.
    pub fn on_back(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.back = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for NavMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::Name(format!("nav-menu-{}", self.id).into());
        let state = window.use_keyed_state(key, cx, new_state);
        // Rows in cursor order, with the panel child that holds each.
        let mut rows = vec![];
        let mut current = None;
        {
            let mut note = |it: &NavItem, child: usize| {
                if it.current && !it.disabled {
                    current.get_or_insert(rows.len());
                }
                rows.push(Row {
                    run: it.run.clone(),
                    keep_open: it.keep_open,
                    disabled: it.disabled,
                    submenu: it.submenu,
                    label: it.label.clone(),
                    shortcut: it.shortcut,
                    child,
                });
            };
            for (child, part) in self.parts.iter().enumerate() {
                match part {
                    Part::Item(it) => note(it, child),
                    Part::Group(_, items) => items.iter().for_each(|it| note(it, child)),
                    Part::Plain(_) => {}
                }
            }
        }
        let exiting = self.exit.is_some();
        let count = rows.len();
        let (page, close_fn, back) = (self.page, self.close, self.back);
        let close_key = self.close_key;
        let (focus, sel, scroll) = state.update(cx, |s, cx| {
            s.rows = rows;
            s.close = close_fn;
            s.back = back;
            s.close_key = close_key;
            if exiting {
                if s.live {
                    // Closed by its owner: hand focus back before the fade, not after it.
                    s.restore(window, cx);
                }
            } else if !s.live || s.page != page {
                if !s.live {
                    s.prev = window.focused(cx).filter(|f| *f != s.focus);
                    s.live = true;
                    window.focus(&s.focus, cx);
                }
                s.page = page;
                s.sel = current;
                if s.sel.is_none() && crate::modality::is_keyboard() {
                    s.move_by(None, 1);
                }
                s.reveal();
            }
            s.sel = s.sel.filter(|i| *i < s.rows.len());
            (s.focus.clone(), s.sel, s.scroll.clone())
        });
        let t = theme(cx);
        let colors = t.colors;
        let weak = state.downgrade();
        let mut index = 0;
        let mut decorate = |it: NavItem| -> AnyElement {
            let i = index;
            index += 1;
            let (on, off) = (sel == Some(i), it.disabled);
            let (w1, w2) = (weak.clone(), weak.clone());
            debug_assert!(it.label.is_some(), "a menu row without a name");
            let row = it
                .content
                .when(on, |d| {
                    d.bg(colors.popover_hover)
                        .when(it.ring, |d| d.border_color(colors.border_focus))
                })
                .when(off, |d| d.opacity(0.4).cursor_default())
                .when(!off && !exiting, |d| {
                    d.on_mouse_move(move |_, window, cx| {
                        let moved = w1.update(cx, |s, cx| {
                            let moved = s.sel != Some(i);
                            if moved {
                                s.sel = Some(i);
                                cx.notify();
                            }
                            moved
                        });
                        if moved.unwrap_or(false) {
                            window.refresh();
                        }
                    })
                    .on_click(move |_, window, cx| activate(&w2, i, window, cx))
                });
            if exiting {
                // On its way out: nothing to read.
                return row.silent().into_any_element();
            }
            let row = row
                .role(it.kind)
                .aria_position_in_set(i + 1)
                .aria_size_of_set(count)
                .when_some(it.label, |d, l| d.aria_label(l))
                .when_some(it.on, |d, v| d.aria_toggled(Toggled::from(v)))
                .when_some(it.shortcut, |d, k| d.aria_keyshortcuts(k.to_string()))
                .when(it.submenu, |d| d.aria_expanded(false))
                .when(on, |d| d.aria_active_descendant());
            A11yDisabled::new(row, off)
                .test_support()
                .into_any_element()
        };
        let children: Vec<AnyElement> = self
            .parts
            .into_iter()
            .map(|p| match p {
                Part::Item(it) => decorate(it),
                Part::Plain(el) => el,
                Part::Group(wrap, items) => {
                    let v = items.into_iter().map(&mut decorate).collect();
                    wrap(v)
                }
            })
            .collect();
        let panel = self
            .panel
            .key_context("FxMenu")
            .track_focus(&focus)
            .children(children);
        let weak = state.downgrade();
        let mut pop = anchored_popover(self.id, self.target, panel)
            .align(self.align)
            .priority(self.priority)
            .exit(self.exit)
            .track_scroll(&scroll)
            .esc_dismisses(false)
            .on_dismiss(move |window, cx| close(&weak, window, cx))
            .semantics(Role::Menu, self.name);
        if let Some(g) = self.gap {
            pop = pop.gap(g.max(px(0.)));
        }
        if let Some(h) = self.max_h {
            pop = pop.max_height(h);
        }
        pop
    }
}
