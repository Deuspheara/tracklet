//! Month grid of a date picker: Monday-first weekday header and a 7-column grid of day cells.
//! Props: month title, leading blanks, days in month, today / selected / cursor day, per-day tone,
//! pick callback.
//! Assistive technology reads a grid called by the month; each day is a button called by its date,
//! marked when selected, and says when it is today or under the keyboard cursor.
//! States: rest, hover (row_hover), today (accent text), selected (accent fill), cursor (focus ring), tone (overdue / soon text).
//! Entry points: `calendar_grid`, `CalendarMonth`.
use super::dialog_card::Observed;
use crate::i18n;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, Hsla, Role, SharedString, Stateful, Window, div, px};
use gpui_base::TestSupportExt as _;
use std::rc::Rc;

/// What the grid draws for one month. All day numbers are 1-based days of that month.
pub struct CalendarMonth {
    /// "November 2026".
    pub title: SharedString,
    /// Empty cells before day 1 (0 = month starts on Monday).
    pub lead_blanks: u32,
    pub days: u32,
    pub today: Option<u32>,
    pub selected: Option<u32>,
    /// Keyboard cursor.
    pub cursor: Option<u32>,
    /// Day -> text tone (overdue / due soon), when it should stand out.
    pub tone: Rc<dyn Fn(u32) -> Option<Hsla>>,
}

const WEEK: [i18n::Msg; 7] = [
    i18n::MAC_UI_WEEK_MON,
    i18n::MAC_UI_WEEK_TUE,
    i18n::MAC_UI_WEEK_WED,
    i18n::MAC_UI_WEEK_THU,
    i18n::MAC_UI_WEEK_FRI,
    i18n::MAC_UI_WEEK_SAT,
    i18n::MAC_UI_WEEK_SUN,
];

/// Weekday header plus the day cells; `on_pick(day)` fires on click.
pub fn calendar_grid(
    m: CalendarMonth,
    on_pick: impl Fn(u32, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Observed<Stateful<Div>> {
    let t = theme(cx);
    let on_pick = Rc::new(on_pick);
    let cell = |label: SharedString| {
        div()
            .size(px(30.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .text_size(t.text.small)
            .child(label)
    };
    let header = div().flex().children(WEEK.iter().map(|w| {
        cell(i18n::t(*w).into())
            .size(px(30.))
            .h(px(24.))
            .text_color(t.colors.text_quaternary)
    }));
    let mut rows: Vec<Div> = vec![];
    let total = m.lead_blanks + m.days;
    let n_rows = total.div_ceil(7);
    for r in 0..n_rows {
        let mut row = div().flex();
        for c in 0..7 {
            let slot = r * 7 + c;
            if slot < m.lead_blanks || slot >= total {
                row = row.child(div().size(px(30.)).flex_none());
                continue;
            }
            let day = slot - m.lead_blanks + 1;
            let (sel, cur, today) = (
                m.selected == Some(day),
                m.cursor == Some(day),
                m.today == Some(day),
            );
            let tone = (m.tone)(day);
            if cur {
                let when = if today {
                    i18n::t(i18n::MAC_UI_COMMA_TODAY)
                } else {
                    ""
                };
                crate::announce_choice("calendar", &format!("{day} {}{when}", m.title));
            }
            let pick = on_pick.clone();
            let said = match (today, cur) {
                (true, true) => Some(i18n::t(i18n::MAC_UI_TODAY_CURSOR)),
                (true, false) => Some(i18n::t(i18n::MAC_UI_TODAY)),
                (false, true) => Some(i18n::t(i18n::MAC_UI_CURSOR)),
                (false, false) => None,
            };
            let button = cell(day.to_string().into())
                .id(("cal-day", day as usize))
                .role(Role::Button)
                .aria_label(format!("{day} {}", m.title))
                .aria_selected(sel)
                .when_some(said, |d, said| d.aria_description(said))
                .cursor_pointer()
                .font_weight(gpui::FontWeight(if sel || today { 600. } else { 400. }))
                .text_color(if sel {
                    t.colors.accent_fg
                } else if let Some(c) = tone {
                    c
                } else if today {
                    t.colors.accent
                } else {
                    t.colors.text
                })
                .when(sel, |d| d.bg(t.colors.accent))
                .when(!sel, |d| d.hover(|d| d.bg(t.colors.row_hover)))
                .when(cur && !sel, |d| {
                    d.border_1().border_color(t.colors.border_focus)
                })
                .on_click(move |_, w, cx| pick(day, w, cx));
            row = row.child(button.test_support());
        }
        rows.push(row);
    }
    div()
        .id("calendar")
        .role(Role::Grid)
        .aria_label(m.title)
        .flex()
        .flex_col()
        .child(header)
        .children(rows)
        .test_support()
}
