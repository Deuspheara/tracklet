//! Date picker body: type-to-parse input, parsed preview, month grid with keyboard cursor, presets.
//!
//! Owns: `Tracklet::render_date_body`.
//! Entry points: `render_date_body` (called by `popover.rs` for `PickerKind::Due`).
//! Depends on: `app::date_parse`, `ui::calendar_grid`, `shared::due`.
//! Keys: Up/Down move a week, Left/Right a day (when the input is empty), PageUp/PageDown a month,
//! Enter applies the typed date or the cursor day, Esc closes.
use super::*;
use crate::app::date_parse::{days_from_civil, month_of, parse_date};
use crate::data::month_long;
use crate::i18n;
use crate::screens::menus::keys::{DateLeft, DateNextMonth, DatePrevMonth, DateRight};
use crate::screens::shared::due::{DueTone, due_label, due_tone};
use gpui::Div;
use std::rc::Rc;

impl Tracklet {
    /// Content of the date popover (the shell, width and anchoring come from the caller).
    pub(crate) fn render_date_body(&mut self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = theme(cx);
        let Some(p) = &self.picker else {
            return div().id("date-body");
        };
        let input = p.input.clone();
        let Some(du) = p.date.clone() else {
            return div().id("date-body");
        };
        let text = input.read(cx).text().to_string();
        let today = today();
        let typed = parse_date(&text, today);
        let (y, m, lead, days, cursor_day) = month_of(du.cursor);
        let (ty, tm, _, _, tday) = month_of(today);
        let (cur_y, cur_m, _, _, cur_day) = month_of(du.current.unwrap_or(i64::MIN / 4));
        let in_month = |yy: i64, mm: u32| yy == y && mm == m;
        let nav = |id: &'static str, glyph: &'static str, months: i64, cx: &mut Context<Self>| {
            let name = if months < 0 {
                i18n::t(i18n::MAC_LISTS_PREVIOUS_MONTH)
            } else {
                i18n::t(i18n::MAC_LISTS_NEXT_MONTH)
            };
            icon_btn(id, glyph, cx).accessibility_label(name).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.move_date_cursor(0, months, cx)
                }),
            )
        };
        let header = div()
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(format!("{} {y}", month_long(m))),
            )
            .child(
                nav("date-prev", "chevron-left", -1, cx).tooltip_with_shortcut(
                    i18n::t(i18n::MAC_LISTS_PREVIOUS_MONTH),
                    crate::keymap::shortcut_for("issue::DatePrevMonth"),
                ),
            )
            .child(
                nav("date-next", "chevron-right", 1, cx).tooltip_with_shortcut(
                    i18n::t(i18n::MAC_LISTS_NEXT_MONTH),
                    crate::keymap::shortcut_for("issue::DateNextMonth"),
                ),
            );
        let tone_theme = t;
        let this = cx.entity();
        let grid = calendar_grid(
            CalendarMonth {
                title: format!("{} {y}", month_long(m)).into(),
                lead_blanks: lead,
                days,
                today: in_month(ty, tm).then_some(tday),
                selected: in_month(cur_y, cur_m)
                    .then_some(cur_day)
                    .filter(|_| du.current.is_some()),
                cursor: Some(cursor_day),
                tone: Rc::new(move |d| {
                    // Only the day that is set carries the urgency colour; past days stay quiet.
                    let abs = days_from_civil(y, m, d);
                    (du.current == Some(abs))
                        .then(|| due_tone(abs, today))
                        .filter(|tone| *tone != DueTone::Calm)
                        .map(|tone| tone.color(&tone_theme))
                }),
            },
            move |d, window, cx| {
                let abs = days_from_civil(y, m, d);
                this.update(cx, |t, cx| t.apply_date_picker(Some(abs), window, cx));
            },
            cx,
        );
        let preview = (!text.trim().is_empty()).then(|| {
            div()
                .h(px(28.))
                .mx(px(8.))
                .mb(px(4.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(t.radii.md)
                .bg(t.colors.popover_field)
                .text_size(t.text.small)
                .child(icon("calendar", 14., t.colors.text_tertiary))
                .child(match typed {
                    Some(d) => div()
                        .text_color(t.colors.text)
                        .child(typed_label(d, today))
                        .into_any_element(),
                    None => div()
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::t(i18n::MAC_LISTS_NO_DATE_MATCHES))
                        .into_any_element(),
                })
        });
        let preset = |id: &'static str, label: &'static str, off: i64, cx: &mut Context<Self>| {
            let chip = div()
                .id(id)
                .h(px(24.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded_full()
                .bg(t.colors.popover_field)
                .text_size(t.text.small)
                .text_color(t.colors.text_secondary)
                .cursor_pointer()
                .hover_bg(t.colors.control_active, t.radii.pill)
                .child(label)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.apply_date_picker(Some(today + off), window, cx)
                }));
            ui::button_semantics(chip, label)
        };
        let has_current = du.current.is_some();
        let footer = div()
            .px(px(8.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(preset("date-today", i18n::t(i18n::MAC_LISTS_TODAY), 0, cx))
            .child(preset(
                "date-tomorrow",
                i18n::t(i18n::MAC_LISTS_TOMORROW),
                1,
                cx,
            ))
            .child(preset(
                "date-next-week",
                i18n::t(i18n::MAC_LISTS_NEXT_WEEK),
                7,
                cx,
            ))
            .child(div().flex_1())
            .when(has_current, |d| {
                let clear = div()
                    .id("date-clear")
                    .h(px(24.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .child(i18n::t(i18n::MAC_LISTS_CLEAR))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.clear_date_picker(window, cx)
                    }));
                d.child(ui::button_semantics(
                    clear,
                    i18n::t(i18n::MAC_LISTS_CLEAR_DATE),
                ))
            });
        div()
            .id("date-body")
            // `DateEmpty` lets Left/Right walk the grid only while the input has no text to move through.
            .key_context(if text.is_empty() {
                "DatePicker DateEmpty"
            } else {
                "DatePicker"
            })
            .on_action(cx.listener(|this, _: &DateLeft, _, cx| this.move_date_cursor(-1, 0, cx)))
            .on_action(cx.listener(|this, _: &DateRight, _, cx| this.move_date_cursor(1, 0, cx)))
            .on_action(
                cx.listener(|this, _: &DatePrevMonth, _, cx| this.move_date_cursor(0, -1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &DateNextMonth, _, cx| this.move_date_cursor(0, 1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ui::input::Up, _, cx| this.move_date_cursor(-7, 0, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ui::input::Down, _, cx| this.move_date_cursor(7, 0, cx)),
            )
            .child(
                div()
                    .h(px(36.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .text_size(t.text.body)
                    .child(div().flex_1().min_w_0().overflow_hidden().child(input))
                    .child(
                        shortcut_chip("D", cx)
                            .h(px(16.))
                            .min_w(px(16.))
                            .text_size(px(10.)),
                    ),
            )
            .children(preview)
            .child(header)
            .child(div().px(px(8.)).child(grid))
            .child(footer)
    }
}

/// What the typed text means: the near name and the date, or the date alone when that is all
/// `due_label` has to say.
fn typed_label(day: i64, today: i64) -> String {
    let (near, date) = (due_label(day, today), fmt_day(day));
    if near == date {
        date
    } else {
        format!("{near} · {date}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_far_date_is_written_once() {
        assert_eq!(typed_label(100, 10), fmt_day(100));
        assert_eq!(typed_label(11, 10), format!("Tomorrow · {}", fmt_day(11)));
    }
}
