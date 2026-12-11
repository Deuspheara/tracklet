//! Placement of open menus: overlay layers, anchors, root/submenu panels.
//!
//! Owns: `render_menu_overlays` (menus + bulk bar + peek), the backdrop and list-menu geometry.
//! Entry points: `render_menu_overlays` (called by the root view).
//! Depends on: `super::menu_rows`, `super::display_popover`, `bulk_bar`, `peek`, `menus`.
use super::*;
use crate::i18n;
use gpui::{KeyDownEvent, Pixels, Size, point};

/// Anchor-probe keys of the operator buttons of the filter chips.
pub(crate) const OP_KEYS: [&str; 8] = [
    "fx-op-0", "fx-op-1", "fx-op-2", "fx-op-3", "fx-op-4", "fx-op-5", "fx-op-6", "fx-op-7",
];
/// Anchor-probe keys of the value buttons of the filter chips.
pub(crate) const VAL_KEYS: [&str; 8] = [
    "fx-val-0", "fx-val-1", "fx-val-2", "fx-val-3", "fx-val-4", "fx-val-5", "fx-val-6", "fx-val-7",
];

impl Tracklet {
    /// Everything this module draws on top of the main view (menus, bulk bar, peek).
    pub(crate) fn render_menu_overlays(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut v = vec![];
        let win = window.viewport_size();
        if let Some(p) = self.render_peek_overlay(cx) {
            v.push(p);
        }
        if let Some(b) = self.render_bulk_bar(cx) {
            v.push(b);
        }
        if let Some(m) = self.render_menu_overlay(win, cx) {
            v.push(m);
        }
        v
    }

    /// The open menu, or its exit (fade over `EXIT_FAST`) for a moment after it closed.
    pub(crate) fn render_menu_overlay(
        &mut self,
        win: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let live = self.fx.menu.clone().map(Some);
        shared::presence::remember("fx-menu", live.as_ref());
        if live.is_some() {
            return self.render_menu_overlay_live(win, cx);
        }
        self.render_ghost(
            "fx-menu",
            ui::motion::EXIT_FAST,
            cx,
            |this, m: Option<Menu>| this.fx.menu = m,
            |this| this.fx.menu.take(),
            |this, cx| this.render_menu_overlay_live(win, cx),
        )
    }

    fn render_menu_overlay_live(
        &mut self,
        win: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let m = self.fx.menu.clone()?;
        if let MenuKind::Confirm(ids) = &m.kind {
            return Some(self.render_confirm_dialog(ids.len(), cx));
        }
        let mut layers: Vec<AnyElement> = vec![];
        let mut panel_has_keys = false;
        match &m.kind {
            MenuKind::Display => layers.push(self.render_display_popover(&m, win, cx)),
            _ => {
                let (panels, has_keys) = self.render_list_menu(&m, cx);
                layers.extend(panels);
                panel_has_keys = has_keys;
            }
        }
        let focus = self.fx.focus.clone();
        let close = |this: &mut Self,
                     _: &gpui::MouseDownEvent,
                     window: &mut Window,
                     cx: &mut Context<Self>| { this.close_menu(window, cx) };
        let key = match &m.kind {
            MenuKind::Filter => "fx-filter",
            MenuKind::Operator(_) => "fx-op",
            MenuKind::Value(_) => "fx-value",
            MenuKind::Display => "fx-display",
            _ => "fx-ctx",
        };
        // A list menu's own panel takes the keyboard and speaks for itself: assistive technology
        // follows a cursor only inside the element that holds it, and a popover is not inside
        // this layer for it. Otherwise the layer does.
        let layer = match &m.kind {
            MenuKind::Display => ui::dialog_semantics(
                div(),
                "fx-backdrop",
                i18n::t(i18n::MAC_LISTS_DISPLAY_OPTIONS),
            ),
            _ => ui::observed(div().id("fx-backdrop")),
        };
        Some(
            deferred(shared::presence::exit_fade(
                layer
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .key_context("FxMenu")
                    .when(!panel_has_keys, |d| d.track_focus(&focus))
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        this.on_menu_key(ev, window, cx)
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(close))
                    .on_mouse_down(MouseButton::Right, |_, _, _| ui::claim_right_click())
                    .on_mouse_down(MouseButton::Right, cx.listener(close))
                    .child(div().id(key).size_full().children(layers)),
                "fx-menu-exit",
            ))
            .with_priority(20)
            .into_any_element(),
        )
    }

    /// Root + submenu panels of a list-style menu (filter, operator, chip value, context). Both
    /// are `anchored_popover`s: the root on its trigger (or the click point), the submenu on the
    /// root panel's right edge (flipping left when it does not fit). The panel of the level that
    /// has the cursor tracks the menu's focus; `false` when there is no panel to.
    fn render_list_menu(&mut self, m: &Menu, cx: &mut Context<Self>) -> (Vec<AnyElement>, bool) {
        let mut out = vec![];
        let (root_w, sub_w) = match &m.kind {
            MenuKind::Ctx { .. } => (240., 240.),
            MenuKind::Operator(_) => (176., 176.),
            _ => (metrics::PICKER_W, metrics::PICKER_W),
        };
        let solo = m.solo || matches!(m.kind, MenuKind::Value(_));
        let entries0 = if solo {
            vec![]
        } else {
            self.menu_entries(m, 0, cx)
        };
        let has_sub = m.sub.is_some();
        let entries1 = if has_sub || solo {
            self.menu_entries(m, 1, cx)
        } else {
            vec![]
        };
        let root_search = matches!(m.kind, MenuKind::Filter);
        let up = matches!(m.kind, MenuKind::Ctx { up: true, .. });
        let fallback = || ui::Target::Point(point(px(270.), px(80.)));
        let target: ui::Target = match &m.kind {
            MenuKind::Filter => anchor_of(cx, "fx-filter-btn").map(Into::into),
            MenuKind::Operator(i) => anchor_of(cx, OP_KEYS[(*i).min(7)]).map(Into::into),
            MenuKind::Value(i) => anchor_of(cx, VAL_KEYS[(*i).min(7)]).map(Into::into),
            MenuKind::Ctx { at, .. } => Some(ui::Target::Point(*at)),
            _ => None,
        }
        .unwrap_or_else(fallback);
        let side = if up { ui::Side::Above } else { ui::Side::Below };
        let gap = if matches!(m.kind, MenuKind::Ctx { .. }) {
            px(0.)
        } else {
            px(ui::POPOVER_GAP)
        };
        let shows_sub = !entries1.is_empty() || (has_sub && m.sub.is_some());
        let sub_has_keys = shows_sub && (m.level == 1 || solo);
        let root_has_keys = !solo && !sub_has_keys;
        let name = match &m.kind {
            MenuKind::Filter => i18n::t(i18n::MAC_LISTS_FILTER),
            MenuKind::Operator(_) => i18n::t(i18n::MAC_LISTS_FILTER_OPERATOR),
            MenuKind::Value(_) => i18n::t(i18n::MAC_LISTS_FILTER_VALUE),
            _ => i18n::t(i18n::MAC_LISTS_ISSUE_ACTIONS),
        };
        let focus = self.fx.focus.clone();
        if !solo {
            let search = root_search.then(|| {
                self.render_menu_search(
                    &m.q[0],
                    i18n::t(i18n::MAC_LISTS_FILTER2),
                    Some("F"),
                    m.level == 0,
                    cx,
                )
            });
            let rows = self.render_menu_rows(&entries0, m.sel[0], 0, m.level == 0, cx);
            self.fx.reveal[0].follow(m.sel[0], m.sel[0]);
            let scroll = &self.fx.reveal[0].handle;
            let panel = self.render_menu_panel(root_w, search, rows, "fx-root-list", scroll, cx);
            let panel = panel.when(root_has_keys, |d| d.track_focus(&focus));
            out.push(
                ui::anchored_popover("fx-root-pop", target, panel)
                    .semantics(gpui::Role::Menu, name)
                    .side(side)
                    .gap(gap)
                    .backdrop(false)
                    .esc_dismisses(false)
                    .into_any_element(),
            );
        }
        if shows_sub {
            let sub_searchable = match (&m.kind, m.sub) {
                (MenuKind::Ctx { .. }, Some(Sub::Assign | Sub::Labels | Sub::Project)) => true,
                (MenuKind::Ctx { .. }, _) => false,
                (_, Some(Sub::Field(_))) => true,
                _ => false,
            };
            let search = sub_searchable.then(|| {
                let ph = match m.sub {
                    Some(Sub::Field(f)) => i18n::fill(
                        i18n::t(i18n::MAC_LISTS_FILTER_FIELD),
                        "field",
                        f.name().to_lowercase(),
                    ),
                    Some(Sub::Labels) => i18n::t(i18n::MAC_LISTS_CHANGE_LABELS).into(),
                    Some(Sub::Assign) => i18n::t(i18n::MAC_LISTS_ASSIGN_TO).into(),
                    Some(Sub::Project) => i18n::t(i18n::MAC_LISTS_ADD_TO_PROJECT).into(),
                    _ => i18n::t(i18n::MAC_LISTS_SEARCH).into(),
                };
                self.render_menu_search(&m.q[1], &ph, None, m.level == 1, cx)
            });
            let rows = self.render_menu_rows(&entries1, m.sel[1], 1, m.level == 1, cx);
            self.fx.reveal[1].follow(m.sel[1], m.sel[1]);
            let scroll = &self.fx.reveal[1].handle;
            let panel = self.render_menu_panel(sub_w, search, rows, "fx-sub-list", scroll, cx);
            let sub_id = match m.sub {
                Some(Sub::Field(_)) => "fx-sub-field",
                _ => "fx-sub",
            };
            let panel = panel.when(sub_has_keys, |d| d.track_focus(&focus));
            let pop = if solo {
                // Only the submenu: it takes the root's place.
                ui::anchored_popover(sub_id, target, panel)
                    .semantics(gpui::Role::Menu, name)
                    .side(side)
                    .gap(gap)
                    .backdrop(false)
                    .esc_dismisses(false)
            } else {
                // Beside the root panel, level with the parent entry.
                let parent_top = m
                    .sub
                    .map(|_| entry_top(&entries0, m.sel[0].min(entries0.len().saturating_sub(1))))
                    .unwrap_or(0.);
                let dy = 4. + if root_search { 36. } else { 0. } + parent_top
                    - if sub_searchable { 4. } else { 0. };
                let root = ui::popover_bounds_of(cx, "fx-root-pop").unwrap_or_else(|| {
                    let t = target.bounds();
                    gpui::Bounds {
                        origin: t.bottom_left(),
                        size: gpui::size(px(root_w), px(0.)),
                    }
                });
                let row = gpui::Bounds {
                    origin: point(root.left(), root.top() + px(dy)),
                    size: gpui::size(root.size.width, px(0.)),
                };
                // A menu inside the menu, called by the row that opened it.
                let parent = entries0
                    .iter()
                    .find(|e| matches!(e.act, Act::Open(s) if Some(s) == m.sub))
                    .map_or_else(
                        || i18n::t(i18n::MAC_LISTS_SUBMENU).to_string(),
                        |e| e.label.clone(),
                    );
                ui::anchored_popover(sub_id, row, panel)
                    .semantics(gpui::Role::Menu, parent)
                    .side(ui::Side::Right)
                    .backdrop(false)
                    .esc_dismisses(false)
            };
            out.push(pop.into_any_element());
        }
        (out, root_has_keys || sub_has_keys)
    }
}
