//! Display popover controls and keyboard: selects, rows, toggles and the dropdown choice enum.
//!
//! Owns: `on_display_key`, `render_display_select/row/toggle`, `DispChoice`.
//! Entry points: used by `display_popover` and `keymap_bindings`.
//! Depends on: `super::state`.
use super::*;

impl Tracklet {
    /// The controls of the display popover on this page, top to bottom, which is the order the
    /// keyboard walks: 0 layout, 1 grouping, 2 sub-grouping, 3 ordering, 4 recency, 5 completed,
    /// 6 sub-issues, `DISP_NESTED` nesting, 7 empty groups (a list) or `DISP_COLUMNS` empty
    /// columns (a board), 8 + i property `i`, `DISP_DEFAULT` set default, `DISP_RESET` reset.
    pub(crate) fn display_controls(&self) -> Vec<usize> {
        // Created / Subscribed are one list, newest first: nothing to group or order.
        let flat = self.flat_list();
        let mut v = vec![];
        if self.offers_board() {
            v.push(0);
        }
        if !flat {
            v.extend([1, 2, 3, 4]);
        }
        v.extend([5, 6]);
        if self.showing_board() {
            v.push(DISP_COLUMNS);
        } else if !flat {
            v.extend([DISP_NESTED, 7]);
        }
        v.extend(Props::SHOWN.map(|i| 8 + i));
        if self.can_set_team_default() && Some(self.fx.display) != self.team_default_showing() {
            v.push(DISP_DEFAULT);
        }
        if self.fx.display != self.display_baseline() {
            v.push(DISP_RESET);
        }
        v
    }

    /// The default the page's team has now, if any (what "set as default" would replace).
    pub(super) fn team_default_showing(&self) -> Option<DisplayOpts> {
        self.display_team().and_then(|t| self.team_default(t))
    }

    pub(crate) fn on_display_key(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.fx.menu.clone() else {
            return;
        };
        let board = self.showing_board();
        let controls = self.display_controls();
        // The cursor starts on the first control this page has.
        let at = controls.iter().position(|c| *c == m.disp_sel).unwrap_or(0);
        let sel = controls[at];
        match k {
            "escape" => {
                if m.drop.is_some() {
                    if let Some(mm) = &mut self.fx.menu {
                        mm.drop = None;
                    }
                } else {
                    return self.close_menu(window, cx);
                }
            }
            "down" | "up" => {
                let d = if k == "down" { 1isize } else { -1 };
                if let Some(mm) = &mut self.fx.menu {
                    let next = (at as isize + d).clamp(0, controls.len() as isize - 1);
                    mm.disp_sel = controls[next as usize];
                    mm.kbd = true;
                    mm.drop = None;
                }
            }
            "left" | "right" if sel == 0 => {
                self.set_layout_mode(k == "right", window, cx);
            }
            "enter" | "space" | " " => {
                let d = self.fx.display;
                match sel {
                    0 => self.set_layout_mode(!board, window, cx),
                    1 => {
                        let n = if board {
                            let all = Grouping::ALL.into_iter().filter(|g| g.makes_columns());
                            cycle(&all.collect::<Vec<_>>(), self.board_grouping())
                        } else {
                            cycle(&Grouping::ALL, d.grouping)
                        };
                        self.set_display_opts(|d| d.grouping = n, cx)
                    }
                    2 => {
                        let n = cycle(&Grouping::ALL, d.sub_grouping);
                        self.set_display_opts(|d| d.sub_grouping = n, cx)
                    }
                    DISP_NESTED => self.set_display_opts(|d| d.nested = !d.nested, cx),
                    DISP_DEFAULT => self.set_team_default(cx),
                    DISP_COLUMNS => {
                        self.set_display_opts(|d| d.show_empty_columns = !d.show_empty_columns, cx)
                    }
                    3 => {
                        let n = cycle(&OrderBy::ALL, d.ordering);
                        self.set_display_opts(|d| d.ordering = n, cx)
                    }
                    4 => self.set_display_opts(|d| d.completed_recency = !d.completed_recency, cx),
                    5 => {
                        let n = cycle(&Completed::ALL, d.completed);
                        self.set_display_opts(|d| d.completed = n, cx)
                    }
                    6 => self.set_display_opts(|d| d.show_sub_issues = !d.show_sub_issues, cx),
                    7 => self.set_display_opts(|d| d.show_empty_groups = !d.show_empty_groups, cx),
                    i if (8..8 + Props::NAMES.len()).contains(&i) => {
                        self.set_display_opts(|d| d.props.toggle(i - 8), cx)
                    }
                    _ => {
                        let base = self.display_baseline();
                        self.set_display_opts(|d| *d = base, cx)
                    }
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub(crate) fn render_display_select(
        &self,
        id: &'static str,
        value: &str,
        w: f32,
        focused: bool,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(value.to_string())
            .w(px(w))
            .h(px(24.))
            .flex_none()
            .px(px(10.))
            .flex()
            .items_center()
            .justify_between()
            .rounded(t.radii.md)
            .border_1()
            .border_color(if focused {
                t.colors.border_focus
            } else {
                gpui::transparent_black()
            })
            .bg(t.colors.popover_field)
            .hover_bg(t.colors.popover_field_on, t.radii.md)
            .text_size(t.text.small)
            .font_weight(FontWeight(450.))
            .text_color(t.colors.text)
            .cursor_pointer()
            .child(ui::trigger_bounds(id))
            .child(value.to_string())
            .child(icon("chevron-down", 12., t.colors.text_tertiary))
    }

    pub(crate) fn render_display_row(
        &self,
        label: &'static str,
        control: impl IntoElement,
        cx: &App,
    ) -> gpui::Div {
        let t = theme(cx);
        div()
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .text_size(t.text.small)
                    .font_weight(FontWeight(450.))
                    .text_color(t.colors.text_meta)
                    .child(label),
            )
            .child(control)
    }

    pub(crate) fn render_display_toggle(
        &self,
        id: &'static str,
        label: &'static str,
        on: bool,
        focused: bool,
        cx: &mut Context<Self>,
        f: impl Fn(&mut DisplayOpts) + 'static,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .id(id)
            .pressable_toggled(label, on)
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .rounded(t.radii.md)
            .cursor_pointer()
            .hover_bg(t.colors.popover_hover, t.radii.md)
            .when(focused, |d| {
                d.border_1().border_color(t.colors.border_focus)
            })
            .text_size(t.text.small)
            .font_weight(FontWeight(450.))
            .text_color(t.colors.text_meta)
            .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
            .child(label)
            .child(switch(on, cx))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.set_display_opts(|d| f(d), cx)),
            )
            .into_any_element()
    }
}

/// Keyboard indexes of the popover's footer and of the nesting switch (out of the properties'
/// range, which starts at 8).
pub(super) const DISP_RESET: usize = 100;
pub(super) const DISP_NESTED: usize = 101;
pub(super) const DISP_DEFAULT: usize = 102;
pub(super) const DISP_COLUMNS: usize = 103;

/// Display popover dropdown choices.
#[derive(Clone, Copy)]
pub(super) enum Act2 {
    Group(Grouping),
    SubGroup(Grouping),
    Order(OrderBy),
    Done(Completed),
}

impl Act2 {
    pub(super) fn apply(self, d: &mut DisplayOpts) {
        match self {
            Act2::Group(g) => d.grouping = g,
            Act2::SubGroup(g) => d.sub_grouping = g,
            Act2::Order(o) => d.ordering = o,
            Act2::Done(c) => d.completed = c,
        }
    }
}

/// Next value after `cur` in `all`, wrapping.
pub(super) fn cycle<T: Copy + PartialEq>(all: &[T], cur: T) -> T {
    let i = all.iter().position(|x| *x == cur).unwrap_or(0);
    all[(i + 1) % all.len()]
}
