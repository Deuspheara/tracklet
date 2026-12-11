//! Column visibility: the `...` menu of a column, collapsed columns (a narrow strip) and the
//! hidden-columns list at the end of the board.
//!
//! Owns: `render_column_menu`, `render_narrow_column`, `render_hidden_columns`, `trigger_key`.
//! Entry points: called from `render_board`.
//! Depends on: `ui::nav_menu`, `columns` (preferences).
use super::columns::ColKey;
use super::props::{BoardFrame, HIDDEN_W, NARROW_W};
use super::*;
use crate::i18n;

/// Bounds key of the `...` button of the column `slug`.
pub(super) fn trigger_key(slug: &str) -> String {
    format!("col-menu:{slug}")
}

impl Tracklet {
    /// The open column menu.
    pub(super) fn render_column_menu(
        &mut self,
        key: &str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let col = self.board_ui.menu?;
        let anchor = shared::popover::trigger(cx, &trigger_key(&col.slug()))?;
        let t = theme(cx);
        let none_hidden = !self.list_ui.prefs.hidden.contains_key(key);
        let this = cx.entity();
        let item = |id: &'static str,
                    glyph: &'static str,
                    label: &'static str,
                    act: fn(&mut Tracklet, &str, ColKey),
                    cx: &App| {
            let row = ui::menu_row(id, false, cx)
                .when(ui::probes_enabled(), |d| {
                    d.relative().child(ui::probe(id.to_string()))
                })
                .child(icon(glyph, 14., t.colors.text_tertiary))
                .child(label);
            let this = this.clone();
            let key = key.to_string();
            ui::NavItem::new(row, move |_, cx| {
                this.update(cx, |t, cx| {
                    t.board_ui.menu = None;
                    act(t, &key, col);
                    cx.notify();
                })
            })
            .label(label)
        };
        let collapse = item(
            "col-collapse",
            "panel-left",
            i18n::t(i18n::MAC_LISTS_COLLAPSE_COLUMN),
            |t, key, col| t.set_column_narrow(key, col, true),
            cx,
        );
        let hide = item(
            "col-hide",
            "x",
            i18n::t(i18n::MAC_LISTS_HIDE_COLUMN),
            |t, key, col| t.set_column_hidden(key, col, true),
            cx,
        );
        let show = item(
            "col-show-all",
            "layout-grid",
            i18n::t(i18n::MAC_LISTS_SHOW_ALL_COLUMNS),
            |t, key, _| t.show_all_columns(key),
            cx,
        )
        .disabled(none_hidden);
        Some(
            ui::nav_menu(
                "board-col-menu",
                i18n::t(i18n::MAC_LISTS_COLUMN_ACTIONS),
                anchor,
                popover_shell(208., cx),
            )
            .align(ui::Align::End)
            .item(collapse)
            .item(hide)
            .item(show)
            .on_close(shared::popover::dismiss_with(cx, |t, _, cx| {
                t.board_ui.menu = None;
                cx.notify();
            }))
            .into_any_element(),
        )
    }

    /// A collapsed column: a strip with its glyph and count. Click opens it; cards drop into it.
    pub(super) fn render_narrow_column(
        &mut self,
        ci: usize,
        col: ColKey,
        ids: Vec<Uuid>,
        frame: &BoardFrame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let key = frame.key.clone();
        let hot = frame.drag.is_some_and(|d| d.over == Some(col));
        let strip = div()
            .id(("column", ci))
            .pressable(self.column_name(col))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("col-{ci}")))
            })
            .w(px(NARROW_W))
            .flex_none()
            .h_full()
            .pt(px(10.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .rounded(t.radii.lg)
            .bg(if hot {
                t.colors.accent_soft
            } else {
                t.colors.group_header.opacity(0.35)
            })
            .border_1()
            .border_color(if hot {
                t.colors.accent.opacity(0.4)
            } else {
                gpui::transparent_black()
            })
            .cursor_pointer()
            .hover(|d| d.border_color(t.colors.border_strong))
            .tooltip_with_shortcut(
                i18n::fill(
                    i18n::t(i18n::MAC_LISTS_EXPAND_COLUMN),
                    "name",
                    self.column_name(col),
                ),
                None,
            )
            .child(self.column_lead(col, cx))
            .child(
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(ids.len().to_string()),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_column_narrow(&key, col, false);
                cx.notify();
            }));
        self.column_drop_target(strip, col, &ids, false, cx)
            .into_any_element()
    }

    /// The columns off this board. Click shows a hidden one again; an empty one, off only while
    /// empty columns are not shown, has nothing to click. Cards drop onto either.
    pub(super) fn render_hidden_columns(
        &mut self,
        hidden: Vec<(usize, ColKey, Vec<Uuid>)>,
        frame: &BoardFrame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let rows: Vec<AnyElement> = hidden
            .into_iter()
            .map(|(ci, col, ids)| {
                let hot = frame.drag.is_some_and(|d| d.over == Some(col));
                let chosen = self.column_hidden(&frame.key, col);
                let key = frame.key.clone();
                let row = div()
                    .id(("hidden-column", ci))
                    .when(ui::probes_enabled(), |d| {
                        d.relative().child(ui::probe(format!("hidden-col-{ci}")))
                    })
                    .h(px(36.))
                    .flex_none()
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(t.radii.md)
                    .border_1()
                    .border_color(if hot {
                        t.colors.accent
                    } else {
                        t.colors.border_subtle
                    })
                    .when(hot, |d| d.bg(t.colors.accent_soft))
                    .relative()
                    .when(chosen, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
                    .child(self.column_lead(col, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.body)
                            .text_color(t.colors.text_secondary)
                            .child(self.column_name(col)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(ids.len().to_string()),
                    )
                    .when(chosen, |d| {
                        d.pressable(self.column_name(col))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.set_column_hidden(&key, col, false);
                                cx.notify();
                            }))
                    });
                self.column_drop_target(row, col, &ids, false, cx)
                    .into_any_element()
            })
            .collect();
        div()
            .id("board-hidden")
            .w(px(HIDDEN_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .child(
                div()
                    .h(px(metrics::GROUP_H))
                    .flex_none()
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .text_size(t.text.small)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_LISTS_HIDDEN_COLUMNS)),
            )
            .children(rows)
            .with_scrollbar()
            .into_any_element()
    }
}
