//! Keyboard and action wiring of the filter/display menus.
//!
//! Owns: the `fx` gpui actions (`OpenFilter`, ...), the menu key handler and `bind_filter_actions`.
//! Entry points: `on_menu_key`, `bind_filter_actions`.
//! Depends on: `super::filter_menu`, `super::display_controls` (display popover keys).
use super::*;
use gpui::{KeyDownEvent, actions};

actions!(fx, [OpenFilter, OpenDisplay, TogglePeek, ClearFilters]);

impl Tracklet {
    // ------------------------------------------------------------------ keyboard
    pub(crate) fn on_menu_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(m) = self.fx.menu.clone() else {
            return;
        };
        cx.stop_propagation();
        let k = ev.keystroke.key.as_str();
        let mods = ev.keystroke.modifiers;
        match m.kind {
            MenuKind::Display => return self.on_display_key(k, window, cx),
            MenuKind::Confirm(_) => {
                match k {
                    "enter" => self.activate_menu_entry(Act::DeleteConfirmed, window, cx),
                    "escape" => self.close_menu(window, cx),
                    _ => {}
                }
                return;
            }
            _ => {}
        }
        let level = m.level;
        let entries = self.menu_entries(&m, level, cx);
        let n = entries.len();
        let step = |from: usize, d: isize| -> usize {
            let mut i = from as isize;
            loop {
                let j = i + d;
                if j < 0 || j >= n as isize {
                    return from;
                }
                i = j;
                if entries[j as usize].selectable() {
                    return j as usize;
                }
            }
        };
        let has_search = matches!(m.kind, MenuKind::Filter | MenuKind::Value(_))
            || (level == 1 && matches!(m.kind, MenuKind::Ctx { .. }));
        let filtering = has_search;
        match k {
            "escape" => {
                if !m.q[level].is_empty() {
                    if let Some(mm) = &mut self.fx.menu {
                        mm.q[level].clear();
                        mm.sel[level] = 0;
                    }
                } else if level == 1 && !m.solo && !matches!(m.kind, MenuKind::Value(_)) {
                    if let Some(mm) = &mut self.fx.menu {
                        mm.level = 0;
                        mm.sub = None;
                    }
                } else {
                    return self.close_menu(window, cx);
                }
            }
            "down" | "up" => {
                let d = if k == "down" { 1 } else { -1 };
                if let Some(mm) = &mut self.fx.menu {
                    mm.sel[level] = step(mm.sel[level], d);
                    mm.kbd = true;
                }
            }
            "home" | "pageup" | "end" | "pagedown" => {
                let mut rows = entries.iter().enumerate().filter(|(_, e)| e.selectable());
                let found = if matches!(k, "home" | "pageup") {
                    rows.next()
                } else {
                    rows.next_back()
                };
                if let (Some((i, _)), Some(mm)) = (found, &mut self.fx.menu) {
                    mm.sel[level] = i;
                    mm.kbd = true;
                }
            }
            "right" => {
                if let Some(e) = entries.get(m.sel[level])
                    && let Act::Open(s) = e.act
                    && level == 0
                {
                    self.open_submenu(s, true, cx);
                    if let Some(mm) = &mut self.fx.menu {
                        mm.kbd = true;
                    }
                }
            }
            "left" => {
                if level == 1 && !m.solo && !matches!(m.kind, MenuKind::Value(_)) {
                    if let Some(mm) = &mut self.fx.menu {
                        mm.level = 0;
                        mm.sub = None;
                    }
                } else {
                    return self.close_menu(window, cx);
                }
            }
            "enter" => {
                if let Some(e) = entries.get(m.sel[level]).cloned()
                    && e.selectable()
                {
                    return self.activate_menu_entry(e.act, window, cx);
                }
            }
            "backspace" => {
                if !m.q[level].is_empty() {
                    if let Some(mm) = &mut self.fx.menu {
                        mm.q[level].pop();
                        mm.sel[level] = 0;
                    }
                } else if matches!(m.kind, MenuKind::Filter) && level == 0 {
                    self.edit_filter(
                        |f| {
                            f.clauses.pop();
                        },
                        cx,
                    );
                }
            }
            _ => {
                if let Some(ch) = ev.keystroke.key_char.as_ref()
                    && !mods.platform
                    && !mods.control
                    && ch.chars().all(|c| !c.is_control())
                    && !ch.is_empty()
                {
                    let ch = ch.clone();
                    // The number beside a row picks it, until something has been typed.
                    if m.q[level].is_empty()
                        && let Some(e) = entries.iter().find(|e| e.numbered(&ch))
                    {
                        return self.activate_menu_entry(e.act.clone(), window, cx);
                    }
                    if let Some(mm) = &mut self.fx.menu {
                        mm.q[level].push_str(&ch);
                        mm.kbd = true;
                    }
                    let mm = self.fx.menu.clone().unwrap();
                    let es = self.menu_entries(&mm, level, cx);
                    let q = mm.q[level].to_lowercase();
                    let first = if filtering {
                        es.iter().position(Entry::selectable)
                    } else {
                        None
                    }
                    .or_else(|| {
                        es.iter()
                            .position(|e| e.selectable() && e.label.to_lowercase().starts_with(&q))
                    });
                    if let Some(mm) = &mut self.fx.menu {
                        mm.sel[level] = first.unwrap_or(0);
                    }
                }
            }
        }
        cx.notify();
    }

    // ------------------------------------------------------------------ actions
    pub(crate) fn bind_filter_actions<E: gpui::InteractiveElement>(
        &self,
        el: E,
        cx: &mut Context<Self>,
    ) -> E {
        el.on_action(
            cx.listener(|this, _: &OpenFilter, window, cx| this.toggle_filter_menu(window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &OpenDisplay, window, cx| {
                this.toggle_display_popover(window, cx)
            }),
        )
        .on_action(cx.listener(|this, _: &TogglePeek, window, cx| {
            // On a collapsed group header, Space opens the group.
            match this.header_cursor() {
                Some(key) if this.detail.is_none() => this.toggle_group(key, cx),
                _ => this.toggle_peek(window, cx),
            }
        }))
        .on_action(cx.listener(|this, _: &ClearFilters, _, cx| this.clear_filters(cx)))
    }
}
