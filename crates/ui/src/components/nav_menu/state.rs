//! State and key handling of an open `nav_menu`: the cursor, focus hand-over and restore, and
//! the keystroke interceptor. Owns: `State`, `Row`, `new_state`, `activate`, `close`, `step`.
//! Not allowed: drawing (see `mod.rs`).
use super::Run;
use gpui::{
    App, Context, FocusHandle, KeystrokeEvent, ScrollHandle, SharedString, Subscription,
    WeakEntity, Window,
};

/// What the key handler needs to know about a row.
#[derive(Clone)]
pub(super) struct Row {
    pub(super) run: Run,
    pub(super) keep_open: bool,
    pub(super) disabled: bool,
    pub(super) submenu: bool,
    pub(super) label: Option<SharedString>,
    pub(super) shortcut: Option<char>,
    /// Index of the panel child holding the row (for scrolling).
    pub(super) child: usize,
}

/// Open-menu state, kept while the menu renders in consecutive frames.
pub(super) struct State {
    pub(super) focus: FocusHandle,
    pub(super) prev: Option<FocusHandle>,
    pub(super) live: bool,
    pub(super) sel: Option<usize>,
    pub(super) page: SharedString,
    pub(super) rows: Vec<Row>,
    pub(super) close: Option<Run>,
    pub(super) back: Option<Run>,
    pub(super) close_key: Option<char>,
    pub(super) scroll: ScrollHandle,
    _keys: Option<Subscription>,
    _release: Option<Subscription>,
}

/// Next enabled row from `from` going `d` (+1 / -1), wrapping; `None` when all are disabled.
fn step(disabled: &[bool], from: Option<usize>, d: isize) -> Option<usize> {
    let n = disabled.len() as isize;
    let start = match from {
        Some(i) => i as isize,
        None if d > 0 => -1,
        None => n,
    };
    (1..=n)
        .map(|k| (start + d * k).rem_euclid(n) as usize)
        .find(|i| !disabled[*i])
}

impl State {
    pub(super) fn move_by(&mut self, from: Option<usize>, d: isize) {
        let off: Vec<bool> = self.rows.iter().map(|r| r.disabled).collect();
        self.sel = step(&off, from, d);
        self.reveal();
    }

    pub(super) fn reveal(&self) {
        if let Some(r) = self.sel.and_then(|i| self.rows.get(i)) {
            self.scroll.scroll_to_item(r.child);
        }
    }

    /// Give focus back to what had it before the menu opened.
    pub(super) fn restore(&mut self, window: &mut Window, cx: &mut App) {
        self.live = false;
        if !self.focus.is_focused(window) {
            return;
        }
        match &self.prev {
            Some(p) => window.focus(p, cx),
            None => window.blur(cx),
        }
    }
}

pub(super) fn activate(state: &WeakEntity<State>, i: usize, window: &mut Window, cx: &mut App) {
    let Some(run) = state
        .update(cx, |s, cx| {
            let row = s.rows.get(i).filter(|r| !r.disabled)?.clone();
            if !row.keep_open {
                s.restore(window, cx);
            }
            Some(row.run)
        })
        .ok()
        .flatten()
    else {
        return;
    };
    run(window, cx);
    window.refresh();
}

pub(super) fn close(state: &WeakEntity<State>, window: &mut Window, cx: &mut App) {
    let Some(done) = state
        .update(cx, |s, cx| {
            s.restore(window, cx);
            s.close.clone()
        })
        .ok()
        .flatten()
    else {
        return;
    };
    done(window, cx);
    window.refresh();
}

fn on_key(state: &WeakEntity<State>, ev: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    let k = &ev.keystroke;
    let key = k.key.as_str();
    if matches!(key, "shift" | "control" | "alt" | "platform" | "function") {
        return;
    }
    let Ok((live, focus)) = state.read_with(cx, |s, _| (s.live, s.focus.clone())) else {
        return;
    };
    // Tab moved focus away before this handler ran (app-wide tab navigation): take it back.
    if !live || (!focus.is_focused(window) && key != "tab") {
        return;
    }
    let m = k.modifiers;
    if m.platform || m.control {
        let d = match key {
            "n" if m.control => 1,
            "p" if m.control => -1,
            // Never let "delete the row under the cursor" run behind an open menu.
            "backspace" | "delete" => return cx.stop_propagation(),
            // Any other shortcut closes the menu and still runs.
            _ => return close(state, window, cx),
        };
        let _ = state.update(cx, |s, cx| {
            s.move_by(s.sel, d);
            cx.notify();
        });
        return cx.stop_propagation();
    }
    crate::modality::note_key();
    cx.stop_propagation();
    window.focus(&focus, cx);
    enum Then {
        Nothing,
        Activate(usize),
        Back,
        Close,
    }
    let then = state
        .update(cx, |s, cx| {
            cx.notify();
            let sel = s.sel;
            match key {
                "down" => s.move_by(sel, 1),
                "up" => s.move_by(sel, -1),
                "tab" => s.move_by(sel, if m.shift { -1 } else { 1 }),
                "home" | "pageup" => s.move_by(None, 1),
                "end" | "pagedown" => s.move_by(None, -1),
                "enter" | "space" => return sel.map_or(Then::Nothing, Then::Activate),
                "right" => {
                    return sel
                        .filter(|i| s.rows.get(*i).is_some_and(|r| r.submenu))
                        .map_or(Then::Nothing, Then::Activate);
                }
                "left" | "backspace" if s.back.is_some() => return Then::Back,
                "escape" if s.back.is_some() => return Then::Back,
                "escape" => return Then::Close,
                _ => {
                    let typed = k.key_char.as_deref().unwrap_or(key);
                    let mut chars = typed.chars().flat_map(char::to_lowercase);
                    let (Some(c), None) = (chars.next(), chars.next()) else {
                        return Then::Nothing;
                    };
                    if s.close_key == Some(c) {
                        return Then::Close;
                    }
                    if let Some(i) = s.rows.iter().position(|r| r.shortcut == Some(c)) {
                        s.sel = Some(i);
                        return Then::Activate(i);
                    }
                    let off: Vec<bool> = s
                        .rows
                        .iter()
                        .map(|r| {
                            r.disabled
                                || !r
                                    .label
                                    .as_ref()
                                    .is_some_and(|l| l.to_lowercase().starts_with(c))
                        })
                        .collect();
                    if let Some(i) = step(&off, sel, 1) {
                        s.sel = Some(i);
                        s.reveal();
                    }
                }
            }
            Then::Nothing
        })
        .unwrap_or(Then::Nothing);
    match then {
        Then::Nothing => window.refresh(),
        Then::Activate(i) => activate(state, i, window, cx),
        Then::Back => {
            if let Ok(Some(back)) = state.read_with(cx, |s, _| s.back.clone()) {
                back(window, cx);
                window.refresh();
            }
        }
        Then::Close => close(state, window, cx),
    }
}

pub(super) fn new_state(window: &mut Window, cx: &mut Context<State>) -> State {
    let weak = cx.weak_entity();
    let keys = cx.intercept_keystrokes(move |ev, window, cx| on_key(&weak, ev, window, cx));
    // Safety net when the owner drops the menu without going through `close`.
    let release = cx.on_release_in(window, |s, window, cx| s.restore(window, cx));
    State {
        focus: cx.focus_handle(),
        prev: None,
        live: false,
        sel: None,
        page: SharedString::default(),
        rows: vec![],
        close: None,
        back: None,
        close_key: None,
        scroll: ScrollHandle::new(),
        _keys: Some(keys),
        _release: Some(release),
    }
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn cursor_wraps_and_skips_disabled_rows() {
        let off = [false, true, false];
        assert_eq!(step(&off, None, 1), Some(0));
        assert_eq!(step(&off, None, -1), Some(2));
        assert_eq!(step(&off, Some(0), 1), Some(2));
        assert_eq!(step(&off, Some(2), 1), Some(0));
        assert_eq!(step(&off, Some(0), -1), Some(2));
        assert_eq!(step(&[true, true], Some(0), 1), None);
        assert_eq!(step(&[], None, 1), None);
    }
}
