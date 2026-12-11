//! The display options popover: List or Board across the top, then grouping (on a board its
//! columns and rows), ordering, toggles, properties and the footer.
//!
//! Owns: `render_display_popover`.
//! Entry points: called from `layout::render_menu_overlay`.
//! Depends on: `super::display_controls`.
use super::display_controls::{Act2, DISP_COLUMNS, DISP_DEFAULT, DISP_NESTED, DISP_RESET};
use super::*;
use crate::i18n;
use gpui::{Hsla, Pixels, Size, point};

/// Room around the popover's options, and the width of every select in it.
const PAD: f32 = 12.;
const SELECT_W: f32 = 160.;

impl Tracklet {
    pub(crate) fn render_display_popover(
        &mut self,
        m: &Menu,
        win: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let d = self.fx.display;
        let board = self.showing_board();
        let controls = self.display_controls();
        let has = |i: usize| controls.contains(&i);
        let sel = if has(m.disp_sel) {
            m.disp_sel
        } else {
            controls[0]
        };
        let kbd = m.kbd;
        let foc = |i: usize| kbd && sel == i;
        let mode_btn = |id: &'static str,
                        ic: &'static str,
                        label: &'static str,
                        on: bool,
                        to_board: bool,
                        cx: &mut Context<Self>| {
            div()
                .id(id)
                .pressable_selected(label, on)
                .relative()
                .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
                .flex_1()
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .rounded_full()
                .border_1()
                .border_color(if foc(0) && on {
                    t.colors.border_focus
                } else {
                    gpui::transparent_black()
                })
                .bg(if on {
                    t.colors.popover_field_on
                } else {
                    t.colors.popover_field
                })
                .text_size(t.text.small)
                .font_weight(FontWeight(450.))
                .text_color(if on {
                    t.colors.text
                } else {
                    t.colors.text_secondary
                })
                .cursor_pointer()
                .when(!on, |d| d.hover_bg(t.colors.popover_field_on, t.radii.pill))
                .child(icon(
                    ic,
                    14.,
                    if on {
                        t.colors.text
                    } else {
                        t.colors.text_secondary
                    },
                ))
                .child(label)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_layout_mode(to_board, window, cx)
                }))
        };
        // What is chosen, and on a board what its columns stand for.
        let columns = if board {
            self.board_grouping()
        } else {
            d.grouping
        };
        let drop_open = m.drop;
        let sel_ctl = |this: &Self,
                       id: &'static str,
                       value: &str,
                       which: Drop,
                       idx: usize,
                       cx: &mut Context<Self>| {
            this.render_display_select(id, value, SELECT_W, foc(idx), cx)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(mm) = &mut this.fx.menu {
                        mm.drop = if mm.drop == Some(which) {
                            None
                        } else {
                            Some(which)
                        };
                    }
                    cx.notify();
                }))
        };
        let dropdown = |this: &Self, which: Drop, cx: &mut Context<Self>| -> Option<AnyElement> {
            if drop_open != Some(which) {
                return None;
            }
            let rows: Vec<(String, bool, Act2)> = match which {
                Drop::Grouping => Grouping::ALL
                    .into_iter()
                    .filter(|g| !board || g.makes_columns())
                    .map(|g| (g.name().to_string(), g == columns, Act2::Group(g)))
                    .collect(),
                Drop::SubGrouping => Grouping::ALL
                    .into_iter()
                    .map(|g| (g.name().to_string(), g == d.sub_grouping, Act2::SubGroup(g)))
                    .collect(),
                Drop::Ordering => OrderBy::ALL
                    .into_iter()
                    .map(|o| (o.name().to_string(), o == d.ordering, Act2::Order(o)))
                    .collect(),
                Drop::Completed => Completed::ALL
                    .into_iter()
                    .map(|c| (c.name().to_string(), c == d.completed, Act2::Done(c)))
                    .collect(),
            };
            let _ = this;
            let els: Vec<AnyElement> = rows
                .into_iter()
                .enumerate()
                .map(|(i, (label, on, a))| {
                    div()
                        .id(("fx-dd", i))
                        .h(px(28.))
                        .flex_none()
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(t.radii.md)
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .cursor_pointer()
                        .hover_bg(t.colors.popover_hover, t.radii.md)
                        .child(label)
                        .when(on, |d| d.child(icon("check", 14., t.colors.text)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if let Some(mm) = &mut this.fx.menu {
                                mm.drop = None;
                            }
                            this.set_display_opts(|d| a.apply(d), cx);
                        }))
                        .into_any_element()
                })
                .collect();
            let trigger = match which {
                Drop::Grouping => "fx-sel-group",
                Drop::SubGrouping => "fx-sel-sub",
                Drop::Ordering => "fx-sel-ord",
                Drop::Completed => "fx-sel-done",
            };
            let anchor = ui::bounds_of(cx, trigger)?;
            Some(
                ui::anchored_popover(
                    "fx-display-drop",
                    anchor,
                    popover_shell(160., cx).children(els),
                )
                .align(ui::Align::End)
                .backdrop(false)
                .esc_dismisses(false)
                .priority(30)
                .into_any_element(),
            )
        };
        let order_toggle = div()
            .id("fx-order-dir")
            .pressable_toggled(i18n::t(i18n::MAC_LISTS_REVERSE_ORDER), d.descending)
            .size(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover_bg(t.colors.popover_hover, t.radii.pill)
            .child(icon(
                "arrow-down-up",
                14.,
                if d.descending {
                    t.colors.text
                } else {
                    t.colors.text_meta
                },
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.set_display_opts(|d| d.descending = !d.descending, cx)
            }));
        let props: Vec<AnyElement> = Props::SHOWN
            .into_iter()
            .map(|i| {
                let on = d.props.get(i);
                div()
                    .id(("fx-prop", i))
                    .pressable_toggled(i18n::t(Props::NAMES[i]), on)
                    .h(px(24.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .border_1()
                    .border_color(if foc(8 + i) {
                        t.colors.border_focus
                    } else {
                        gpui::transparent_black()
                    })
                    .bg(if on {
                        t.colors.popover_field_on
                    } else {
                        t.colors.popover_field
                    })
                    .text_size(t.text.small)
                    .font_weight(FontWeight(450.))
                    .text_color(if on {
                        t.colors.text
                    } else {
                        t.colors.text_tertiary
                    })
                    .cursor_pointer()
                    .when(!on, |c| c.hover_bg(t.colors.popover_field_on, t.radii.pill))
                    .child(i18n::t(Props::NAMES[i]))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_display_opts(|d| d.props.toggle(i), cx)
                    }))
                    .into_any_element()
            })
            .collect();
        let dirty = d != self.display_baseline();
        let footer = |id: &'static str, label: &'static str, color: Hsla, focused: bool| {
            div()
                .id(id)
                .pressable(label)
                .h(px(24.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded_full()
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(if focused { t.colors.text } else { color })
                .cursor_pointer()
                .hover(|d| d.text_color(t.colors.text))
                .hover_bg(t.colors.popover_hover, t.radii.pill)
                .child(label)
        };
        // A rule from one side of the popover to the other, between two groups of options.
        let rule = || {
            div()
                .h(px(1.))
                .flex_none()
                .mx(px(-PAD))
                .my(px(4.))
                .bg(t.colors.border_strong)
        };
        let section = |label: &'static str, color: Hsla| {
            div()
                .h(px(24.))
                .flex_none()
                .flex()
                .items_center()
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(color)
                .child(label)
        };
        let group_sel = div()
            .relative()
            .child(sel_ctl(
                self,
                "fx-sel-group",
                columns.name(),
                Drop::Grouping,
                1,
                cx,
            ))
            .children(dropdown(self, Drop::Grouping, cx));
        let sub_sel = div()
            .relative()
            .child(sel_ctl(
                self,
                "fx-sel-sub",
                d.sub_grouping.name(),
                Drop::SubGrouping,
                2,
                cx,
            ))
            .children(dropdown(self, Drop::SubGrouping, cx));
        let ord_sel = div()
            .relative()
            .child(
                self.render_display_select("fx-sel-ord", d.ordering.name(), SELECT_W, foc(3), cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(mm) = &mut this.fx.menu {
                            mm.drop = if mm.drop == Some(Drop::Ordering) {
                                None
                            } else {
                                Some(Drop::Ordering)
                            };
                        }
                        cx.notify();
                    })),
            )
            .children(dropdown(self, Drop::Ordering, cx));
        let done_sel = div()
            .relative()
            .child(sel_ctl(
                self,
                "fx-sel-done",
                d.completed.name(),
                Drop::Completed,
                5,
                cx,
            ))
            .children(dropdown(self, Drop::Completed, cx));
        let body = popover_shell(300., cx)
            .p(px(PAD))
            .gap(px(8.))
            .when(has(0), |p| {
                p.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .mb(px(4.))
                        .child(mode_btn(
                            "fx-mode-list",
                            "layout-list",
                            i18n::t(i18n::MAC_LISTS_LIST),
                            !board,
                            false,
                            cx,
                        ))
                        .child(mode_btn(
                            "fx-mode-board",
                            "layout-grid",
                            i18n::t(i18n::MAC_LISTS_BOARD),
                            board,
                            true,
                            cx,
                        )),
                )
            })
            .when(has(1), |p| {
                let label = if board {
                    i18n::t(i18n::MAC_LISTS_COLUMNS)
                } else {
                    i18n::t(i18n::MAC_LISTS_GROUPING)
                };
                p.child(self.render_display_row(label, group_sel, cx))
            })
            .when(has(2), |p| {
                let label = if board {
                    i18n::t(i18n::MAC_LISTS_ROWS)
                } else {
                    i18n::t(i18n::MAC_LISTS_SUB_GROUPING)
                };
                p.child(self.render_display_row(label, sub_sel, cx))
            })
            .when(has(3), |p| {
                p.child(self.render_display_row(
                    i18n::t(i18n::MAC_LISTS_ORDERING),
                    div().flex().gap(px(6.)).child(order_toggle).child(ord_sel),
                    cx,
                ))
            })
            .when(has(4), |p| {
                p.child(self.render_display_toggle(
                    "fx-t-recency",
                    i18n::t(i18n::MAC_LISTS_COMPLETED_BY_RECENCY),
                    d.completed_recency,
                    foc(4),
                    cx,
                    |d| d.completed_recency = !d.completed_recency,
                ))
            })
            .when(has(1), |p| p.child(rule()))
            .child(self.render_display_row(i18n::t(i18n::MAC_LISTS_COMPLETED_ISSUES), done_sel, cx))
            .child(self.render_display_toggle(
                "fx-t-subs",
                i18n::t(i18n::MAC_LISTS_SHOW_SUB_ISSUES),
                d.show_sub_issues,
                foc(6),
                cx,
                |d| d.show_sub_issues = !d.show_sub_issues,
            ))
            .when(has(DISP_NESTED), |p| {
                p.child(self.render_display_toggle(
                    "fx-t-nested",
                    i18n::t(i18n::MAC_LISTS_NESTED_SUB_ISSUES),
                    d.nested,
                    foc(DISP_NESTED),
                    cx,
                    |d| d.nested = !d.nested,
                ))
            })
            .child(rule())
            .when(has(7), |p| {
                p.child(section(
                    i18n::t(i18n::MAC_LISTS_LIST_OPTIONS),
                    t.colors.text,
                ))
                .child(self.render_display_toggle(
                    "fx-t-empty",
                    i18n::t(i18n::MAC_LISTS_SHOW_EMPTY_GROUPS),
                    d.show_empty_groups,
                    foc(7),
                    cx,
                    |d| d.show_empty_groups = !d.show_empty_groups,
                ))
            })
            .when(has(DISP_COLUMNS), |p| {
                p.child(section(
                    i18n::t(i18n::MAC_LISTS_BOARD_OPTIONS),
                    t.colors.text,
                ))
                .child(self.render_display_toggle(
                    "fx-t-columns",
                    i18n::t(i18n::MAC_LISTS_SHOW_EMPTY_COLUMNS),
                    d.show_empty_columns,
                    foc(DISP_COLUMNS),
                    cx,
                    |d| d.show_empty_columns = !d.show_empty_columns,
                ))
            })
            .child(section(
                i18n::t(i18n::MAC_LISTS_DISPLAY_PROPERTIES),
                t.colors.text_meta,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .gap_x(px(6.))
                    .children(props),
            )
            .when(has(DISP_DEFAULT) || dirty, |p| {
                p.child(rule()).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.))
                        .children(dirty.then(|| {
                            footer(
                                "fx-reset",
                                i18n::t(i18n::MAC_LISTS_RESET),
                                t.colors.text,
                                foc(DISP_RESET),
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    let base = this.display_baseline();
                                    this.set_display_opts(|d| *d = base, cx)
                                },
                            ))
                        }))
                        .children(has(DISP_DEFAULT).then(|| {
                            footer(
                                "fx-default",
                                i18n::t(i18n::MAC_LISTS_SET_DEFAULT_FOR_EVERYONE),
                                t.colors.text_link,
                                foc(DISP_DEFAULT),
                            )
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.set_team_default(cx)
                                }),
                            )
                        })),
                )
            });
        let (target, align) = match anchor_of(cx, "fx-display-btn") {
            Some(b) => (ui::Target::Bounds(b), ui::Align::End),
            None => (
                ui::Target::Point(point(win.width - px(340.), px(84.))),
                ui::Align::Start,
            ),
        };
        ui::anchored_popover("fx-display-pop", target, body)
            .align(align)
            .backdrop(false)
            .esc_dismisses(false)
            .into_any_element()
    }
}
