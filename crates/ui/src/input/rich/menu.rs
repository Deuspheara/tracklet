//! Rich-text slash and mention menus: query tracking, filtering, keyboard navigation, applying
//! a choice and rendering the popover (`anchored_popover` at the caret). Entry points:
//! `refresh_menu`, `menu_move`, `menu_apply`, `track_caret`, `menu_element`; queries
//! `caret_bounds`, `menu_status`.
use super::*;
use crate::components::anchored_popover;
use crate::i18n;

const MENU_W: f32 = 264.;
const MENU_ROW_H: f32 = 28.;
/// Taller lists scroll (the popover also caps itself to the room in the window).
const MENU_MAX_H: f32 = 320.;
/// Mention results offered at once.
const MENTION_LIMIT: usize = 50;

impl TextInput {
    /// After an insert at `at`: open/refresh/close the slash and mention menus.
    pub(in crate::input) fn refresh_menu(
        &mut self,
        inserted: Option<(&str, usize)>,
        cx: &mut Context<Self>,
    ) {
        if !self.rich {
            return;
        }
        if let Some((txt, at)) = inserted
            && self.menu.is_none()
            && txt.chars().count() == 1
        {
            let c = txt.chars().next().unwrap_or(' ');
            let before_ok = at == 0
                || self.content[..at]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace);
            if c == '/' && before_ok && !matches!(self.block_at(at), Block::Code | Block::Diagram) {
                self.menu = Some(MenuState {
                    kind: MenuKind::Slash,
                    anchor: at,
                    sel: 0,
                });
                self.menu_scroll = gpui::ScrollHandle::new();
            } else if c == '@' && before_ok && !self.candidates.is_empty() {
                self.menu = Some(MenuState {
                    kind: MenuKind::Mention,
                    anchor: at,
                    sel: 0,
                });
                self.menu_scroll = gpui::ScrollHandle::new();
            }
        }
        // A column's menu has no query: writing anything leaves it.
        if matches!(self.menu, Some(m) if m.kind == MenuKind::Table) {
            if inserted.is_some() {
                self.menu = None;
            }
        } else if let Some(m) = self.menu {
            let cur = self.cursor_offset();
            let ok = cur > m.anchor
                && m.anchor < self.content.len()
                && self.content[m.anchor..].starts_with(if m.kind == MenuKind::Slash {
                    '/'
                } else {
                    '@'
                })
                && !self.content[m.anchor..cur].contains('\n')
                && !(m.kind == MenuKind::Slash && self.content[m.anchor..cur].contains(' '))
                && self.content[m.anchor..cur]
                    .chars()
                    .filter(|c| *c == ' ')
                    .count()
                    < 2
                && !self.menu_items().is_empty();
            if !ok {
                self.menu = None;
            } else {
                let n = self.menu_items_len();
                if let Some(m) = &mut self.menu {
                    m.sel = m.sel.min(n.saturating_sub(1));
                    self.menu_scroll.scroll_to_item(m.sel);
                }
            }
        }
        cx.notify();
    }

    pub(in crate::input) fn menu_query(&self) -> String {
        match self.menu {
            Some(m) if m.kind != MenuKind::Table && self.cursor_offset() > m.anchor => self
                .content
                .get(m.anchor + 1..self.cursor_offset())
                .unwrap_or("")
                .to_lowercase(),
            _ => String::new(),
        }
    }

    /// Whether an action applies where the menu was opened: a table offers its own, an
    /// image its widths.
    fn offered(&self, action: SlashAction) -> bool {
        let at = self.menu.map_or(self.cursor_offset(), |m| m.anchor);
        match (self.block_at(at), action) {
            (Block::Table, a) => matches!(a, SlashAction::Table(_)),
            (Block::Image, a) => matches!(a, SlashAction::Width(_)),
            (_, a) => !matches!(a, SlashAction::Table(_) | SlashAction::Width(_)),
        }
    }

    pub(in crate::input) fn slash_matches(&self) -> Vec<usize> {
        let q = self.menu_query();
        SLASH
            .iter()
            .enumerate()
            .filter(|(_, (_, _, _, action))| self.offered(*action))
            .filter(|(_, (l, _, kw, _))| {
                q.is_empty()
                    || i18n::t(*l).to_lowercase().contains(&q)
                    || l.english().to_lowercase().contains(&q)
                    || kw.contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub(in crate::input) fn mention_matches(&self) -> Vec<usize> {
        let q = self.menu_query();
        self.candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                q.is_empty()
                    || c.label.to_lowercase().contains(&q)
                    || c.sub.to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .take(MENTION_LIMIT)
            .collect()
    }

    pub(in crate::input) fn menu_items(&self) -> Vec<MenuItem> {
        match self.menu.map(|m| m.kind) {
            Some(MenuKind::Slash | MenuKind::Table) => self
                .slash_matches()
                .into_iter()
                .map(|i| MenuItem {
                    label: i18n::t(SLASH[i].0).to_string(),
                    hint: SLASH[i].1.to_string(),
                })
                .collect(),
            Some(MenuKind::Mention) => self
                .mention_matches()
                .into_iter()
                .map(|i| MenuItem {
                    label: self.candidates[i].label.clone(),
                    hint: self.candidates[i].sub.clone(),
                })
                .collect(),
            None => vec![],
        }
    }

    pub(in crate::input) fn menu_items_len(&self) -> usize {
        match self.menu.map(|m| m.kind) {
            Some(MenuKind::Slash | MenuKind::Table) => self.slash_matches().len(),
            Some(MenuKind::Mention) => self.mention_matches().len(),
            None => 0,
        }
    }

    pub(in crate::input) fn menu_move(&mut self, d: isize, cx: &mut Context<Self>) -> bool {
        let n = self.menu_items_len();
        let Some(m) = &mut self.menu else {
            return false;
        };
        if n > 0 {
            m.sel = (m.sel as isize + d).rem_euclid(n as isize) as usize;
            self.menu_scroll.scroll_to_item(m.sel);
        }
        cx.notify();
        true
    }

    pub(in crate::input) fn menu_apply(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.menu.take() else { return };
        let cur = self.cursor_offset();
        match m.kind {
            MenuKind::Slash | MenuKind::Table => {
                let idx = self.slash_matches_for(m).get(m.sel).copied();
                let Some(i) = idx else { return };
                if m.kind == MenuKind::Slash {
                    self.delete_range(m.anchor..cur, cx);
                }
                self.slash_apply(SLASH[i].3, cx);
            }
            MenuKind::Mention => {
                let idx = self.mention_matches_for(m).get(m.sel).copied();
                let Some(i) = idx else { return };
                let cand = self.candidates[i].clone();
                let text = match cand.mention.kind {
                    MentionKind::User => format!("@{}", cand.label),
                    MentionKind::Issue => cand.label.clone(),
                };
                let with = format!("{text} ");
                self.content =
                    (self.content[..m.anchor].to_owned() + &with + &self.content[cur..]).into();
                let end = m.anchor + with.len();
                self.selected_range = end..end;
                self.emit_change(m.anchor..cur, &with, cx);
                cx.emit(RichEvent::MentionAdded {
                    range: m.anchor..m.anchor + text.len(),
                    mention: cand.mention,
                });
            }
        }
        cx.notify();
    }

    /// Carry out a chosen action at the caret.
    fn slash_apply(&mut self, action: SlashAction, cx: &mut Context<Self>) {
        let at = self.cursor_offset();
        let line = self.line_bounds(at);
        match action {
            SlashAction::NewTable => self.insert_table(cx),
            SlashAction::PickImage => cx.emit(RichEvent::PickImage),
            SlashAction::Table(op) => self.table_op(op, cx),
            SlashAction::Width(percent) => {
                if let Some(id) = self.image_at(at) {
                    self.set_image_width(line.start, id, percent, cx);
                }
            }
            SlashAction::Block(b) => {
                // A diagram starts with an example, so that there is something to see.
                if b == Block::Diagram && line.is_empty() {
                    let example = "graph LR\n  A[Start] --> B[Done]";
                    self.splice(at..at, example, cx);
                    for row in [line.start, line.start + "graph LR\n".len()] {
                        cx.emit(RichEvent::SetBlock { at: row, block: b });
                    }
                    return;
                }
                cx.emit(RichEvent::SetBlock {
                    at: line.start,
                    block: b,
                });
                if b == Block::Divider {
                    // a rule is an empty line: continue on a fresh paragraph below
                    self.splice(at..at, "\n", cx);
                }
            }
        }
    }

    // The query depends on `self.menu`, which `take()` cleared: recompute with the old state.
    pub(in crate::input) fn slash_matches_for(&mut self, m: MenuState) -> Vec<usize> {
        self.menu = Some(m);
        let r = self.slash_matches();
        self.menu = None;
        r
    }
    pub(in crate::input) fn mention_matches_for(&mut self, m: MenuState) -> Vec<usize> {
        self.menu = Some(m);
        let r = self.mention_matches();
        self.menu = None;
        r
    }

    /// Window-space box the open menu hangs from (the caret line), as last painted.
    pub fn caret_bounds(&self) -> Option<Bounds<Pixels>> {
        self.caret
    }

    /// The open menu: `(cursor row, row count, cursor row visible in the panel)`.
    pub fn menu_status(&self) -> Option<(usize, usize, bool)> {
        let sel = self.menu?.sel;
        let view = self.menu_scroll.bounds();
        let shown = self.menu_scroll.bounds_for_item(sel).is_some_and(|row| {
            let top = row.top() + self.menu_scroll.offset().y;
            let slack = px(1.);
            top + slack >= view.top() && top + row.size.height <= view.bottom() + slack
        });
        Some((sel, self.menu_items_len(), shown))
    }

    /// After painting: remember where the caret is, and repaint once if an open menu must follow
    /// it (render runs before the text is shaped, so it works from the previous frame).
    pub(in crate::input) fn track_caret(
        input: &Entity<Self>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let moved = input.update(cx, |i, _| {
            if !i.rich {
                return false;
            }
            let cur = i.cursor_offset();
            let caret = i.position_for_index(cur).map(|p| {
                // Stay under the trigger character while the query is typed on its line.
                let x = i
                    .menu
                    .and_then(|m| i.position_for_index(m.anchor))
                    .filter(|a| a.y == p.y)
                    .map_or(p.x, |a| a.x);
                Bounds::new(
                    point(bounds.left() + x, bounds.top() + p.y),
                    size(px(1.), i.lines_lh_at(cur)),
                )
            });
            let moved = i.caret != caret;
            i.caret = caret;
            moved && i.menu.is_some()
        });
        if moved {
            let input = input.clone();
            window.defer(cx, move |_, cx| input.update(cx, |_, cx| cx.notify()));
        }
    }

    /// The open menu as an anchored popover under the caret (above it when there is no room). The
    /// editor keeps focus: keys keep editing the query, Up / Down / Enter / Esc drive the menu.
    pub(in crate::input) fn menu_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let m = self.menu?;
        let items = self.menu_items();
        if items.is_empty() {
            return None;
        }
        let caret = self.caret?;
        let t = theme(cx);
        let mut shell = popover_shell(MENU_W, cx);
        for (i, it) in items.into_iter().enumerate() {
            shell = shell.child(
                div()
                    .id(("menu-item", i))
                    .h(px(MENU_ROW_H))
                    .flex_none()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .rounded(t.radii.md)
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .when(i == m.sel, |d| d.bg(t.colors.popover_hover))
                    .cursor_pointer()
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                        if let Some(m) = &mut this.menu
                            && m.sel != i
                        {
                            m.sel = i;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            if let Some(m) = &mut this.menu {
                                m.sel = i;
                            }
                            this.menu_apply(window, cx);
                            window.focus(&this.focus_handle, cx);
                        }),
                    )
                    .child(div().min_w_0().truncate().child(it.label))
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(110.))
                            .truncate()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(it.hint),
                    ),
            );
        }
        let this = cx.entity();
        Some(
            anchored_popover("rich-menu", caret, shell)
                .max_height(px(MENU_MAX_H))
                .priority(40)
                .track_scroll(&self.menu_scroll)
                // Esc arrives as the editor's own `Escape` action.
                .esc_dismisses(false)
                .on_dismiss(move |window, cx| {
                    this.update(cx, |input, cx| {
                        input.menu = None;
                        window.focus(&input.focus_handle, cx);
                        cx.notify();
                    })
                })
                .into_any_element(),
        )
    }
}
