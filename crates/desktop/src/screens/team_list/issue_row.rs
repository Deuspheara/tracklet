//! One issue row of the team list: selection checkbox (in the left gutter), priority, id, status,
//! title, pills, date, assignee. Each property opens its picker; the row selects, opens and drags.
//!
//! Owns: `render_issue_row` (a pure function of `RowData` + selection state).
//! Entry points: `render_issue_row` (called from `render_list_item`).
//! Depends on: `team_list::KBD_NAV`, `shared::inline_edit`, `row_drag`, `select`.
use super::row_drag::{self, ListDrag};
use super::*;
use crate::i18n;
use crate::screens::shared::inline_edit::{Prop, glyph_trigger, prop_trigger};
use std::sync::atomic::Ordering;

/// Labels a row spells out; more of them collapse into one counted pill. Windows narrower than
/// `NARROW_WIN` spell out one.
const NAMED_LABELS: usize = 2;
const NARROW_WIN: f32 = 1280.;
/// A title longer than this (characters) keeps `LONG_TITLE_MIN_W` px of the row.
const LONG_TITLE: usize = 20;
const LONG_TITLE_MIN_W: f32 = 150.;
const TITLE_SHRINK: f32 = 100.;
/// The checkbox hit box in the left gutter.
const CHECK_HIT: f32 = 22.;
const CHECK_LEFT: f32 = 15.;
/// Half the 24 px pill height.
const PILL_RADIUS: f32 = 12.;

impl Tracklet {
    /// Render one issue row; `selected` is the cursor/detail row, `checked` the multi-selection.
    pub(crate) fn render_issue_row(
        &self,
        item_ix: usize,
        rd: RowData,
        selected: bool,
        checked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = rd.id;
        let app = cx.weak_entity();
        let day = today();
        let due = rd.due.map(|d| {
            let label = match d - day {
                0 => i18n::t(i18n::MAC_LISTS_TODAY).to_string(),
                1 => i18n::t(i18n::MAC_LISTS_TOMORROW).to_string(),
                _ => fmt_day(d),
            };
            (label, d <= day && rd.kind < STATE_DONE)
        });
        let props = self.fx.display.props;
        let selecting = !self.multi.is_empty();
        let keyboard = KBD_NAV.load(Ordering::Relaxed);
        let show_box = checked || selecting || (selected && keyboard);
        let checkbox = div()
            .id(("check", id.as_u128() as usize))
            .pressable_toggled(i18n::t(i18n::MAC_LISTS_SELECT_ISSUE), checked)
            .absolute()
            .left(px(CHECK_LEFT))
            .top((t.row_height - px(CHECK_HIT)) / 2.)
            .size(px(CHECK_HIT))
            .flex()
            .items_center()
            .justify_center()
            .when(!show_box, |d| d.opacity(0.))
            .when(!keyboard, |d| d.group_hover("row", |d| d.opacity(1.)))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("check:{id}")))
            })
            .child(row_checkbox(checked, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&this.focus, cx);
                if ev.modifiers().shift {
                    this.click_select(id, ev.modifiers(), cx);
                } else {
                    this.toggle_selected(id, cx);
                }
            }));
        let prio_slot = match props.priority {
            true => glyph_trigger(
                &app,
                "row",
                Prop::Priority,
                id,
                14.,
                priority_pop(("list-row", id), rd.priority, cx),
                cx,
            ),
            false => div().size(px(14.)).flex_none(),
        };
        let pill_trigger =
            |prop: Prop, cx: &App| prop_trigger(&app, "row", prop, id, px(PILL_RADIUS), cx);
        let group = self.group_of(id);
        let manual = self.fx.display.ordering == OrderBy::Manual;
        // Flat lists are ordered by date: there is nothing a drag could change there.
        let flat = self.view == View::MyIssues && self.my_ui.tab.flat();
        let draggable = !flat && (manual || group.is_some());
        let title = rd.title.clone();
        let drag_app = app.clone();
        let line = t.colors.accent;
        div()
            .id(("row", item_ix))
            .pressable_selected(format!("{} {}", rd.ident, rd.title), selected)
            .when(selected, |d| d.aria_active_descendant())
            .group("row")
            .relative()
            .h(t.row_height)
            .w_full()
            .pl(px(metrics::ROW_PAD_L))
            .pr(px(metrics::ROW_PAD_R))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                ui::row_band(cx)
                    .when(checked, |d| d.bg(t.colors.row_selected))
                    .when(selected && !checked, |d| d.bg(t.colors.row_hover))
                    // Keyboard modality suppresses hover styling (interactions.md 1.1).
                    .when(!selected && !checked && !keyboard, |d| {
                        d.group_hover("row", |h| h.bg(t.colors.row_hover))
                    }),
            )
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("list-row:{id}")))
            })
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                KBD_NAV.store(false, Ordering::Relaxed);
                if let Some(ix) = this.query.ids().iter().position(|x| *x == id) {
                    this.cursor = ix;
                    this.list_ui.header = None;
                }
                window.focus(&this.focus, cx);
                if !this.click_select(id, ev.modifiers(), cx)
                    // A finger has no hover or cursor to select with: one tap opens.
                    && (ev.click_count() >= 2
                        || this.detail.is_some()
                        || crate::platform::touch_screen())
                {
                    this.open_detail(id, window, cx);
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.open_context_menu(id, ev.position, window, cx)
                }),
            )
            .when(draggable, |d| {
                d.on_drag(DragIssue(id, title), move |drag, _, window, cx| {
                    let at = window.mouse_position();
                    let ids = drag_app
                        .upgrade()
                        .map_or_else(|| vec![drag.0], |a| a.read(cx).drag_ids(drag.0));
                    let label = match ids.len() {
                        1 => drag.1.clone(),
                        n => i18n::fill(i18n::t(i18n::MAC_LISTS_N_ISSUES), "n", n),
                    };
                    *cx.default_global::<ListDrag>() = ListDrag {
                        grabbed: drag.0,
                        ids,
                        group,
                        manual,
                        start: at,
                    };
                    cx.new(|_| Ghost(label))
                })
                // The grabbed row accepts too, so that a slipped click is not lost.
                .can_drop(move |_, _, cx| {
                    row_drag::grabbed(id, cx) || row_drag::accepts_row(id, group, cx)
                })
                .on_drop(cx.listener(move |this, d: &DragIssue, window, cx| {
                    if !this.drop_slipped(id, window, cx) {
                        this.drop_on_row(d.0, id, cx)
                    }
                    cx.notify();
                }))
            })
            // Insertion line above the row while a drag that would move there hovers it.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .rounded_full()
                    .can_drop(move |_, _, cx| row_drag::accepts_row(id, group, cx))
                    .group_drag_over::<DragIssue>("row", move |d| d.bg(line)),
            )
            .when_some(ui::motion::flash_start(id.as_u128()), |d, start| {
                d.child(gpui::AnimationExt::with_animation(
                    div().absolute().inset_0().bg(t.colors.row_selected),
                    ("row-flash", id.as_u128() as usize ^ start as usize),
                    gpui::Animation::new(ui::motion::FLASH).with_easing(gpui::ease_out_quint()),
                    |d, p| d.opacity(1. - p),
                ))
            })
            .child(checkbox)
            .children(
                self.list_ui
                    .depth
                    .get(&id)
                    .map(|d| div().w(px(20. * (*d).min(6) as f32)).flex_none()),
            )
            .child(prio_slot)
            .when(props.id, |d| {
                d.child(
                    div()
                        .ml(px(10.))
                        .min_w(px(46.))
                        .whitespace_nowrap()
                        .flex_none()
                        .text_size(t.text.small)
                        .text_color(if selected {
                            t.colors.text
                        } else {
                            t.colors.text_tertiary
                        })
                        .font_features(ui::tabular_digits())
                        .child(rd.ident.clone()),
                )
            })
            .when(props.status, |d| {
                d.child(
                    div()
                        .ml(px(if props.id { 9. } else { 0. }))
                        .flex_none()
                        .child(glyph_trigger(
                            &app,
                            "row",
                            Prop::Status,
                            id,
                            14.,
                            status_pop(("list-row", id), rd.kind, rd.color, 14.),
                            cx,
                        )),
                )
            })
            .child(
                ui::truncate_with_tooltip(("row-title", item_ix), rd.title.clone(), t.text.body)
                    .ml(px(if props.status || props.id { 9. } else { 10. }))
                    // A long title gives way first, down to a readable stretch; then the chips. A
                    // short one stays whole.
                    .map(|d| match rd.title.chars().count() > LONG_TITLE {
                        true => d.flex_shrink(TITLE_SHRINK).min_w(px(LONG_TITLE_MIN_W)),
                        false => d.flex_shrink_0(),
                    })
                    .font_weight(FontWeight(500.))
                    .text_color(if rd.pending_number {
                        t.colors.text_tertiary
                    } else {
                        t.colors.text
                    }),
            )
            .when_some(rd.parent.clone(), |d, p| {
                d.child(
                    div()
                        .ml(px(8.))
                        .min_w_0()
                        .max_w(px(96.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_color(t.colors.text_meta)
                        .child(icon("chevron-right", 12., t.colors.text_meta))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(p),
                        ),
                )
            })
            .child(div().flex_1().min_w_0())
            .child(
                div()
                    .ml(px(8.))
                    .min_w_0()
                    .overflow_hidden()
                    // A chip shows whole or not at all: one that does not fit wraps to a line the
                    // row clips. Reversed, so that the last added here (first on screen) goes first:
                    // the children below run from right to left.
                    .h(px(PILL_RADIUS * 2.))
                    .flex()
                    .flex_row_reverse()
                    .flex_wrap()
                    .items_center()
                    .gap(px(2.))
                    .when_some(due.filter(|_| props.due), |d, (label, over)| {
                        let color = if over {
                            t.colors.danger
                        } else {
                            t.colors.text_tertiary
                        };
                        let lead = icon("calendar", 14., color).into_any_element();
                        d.child(pill_trigger(Prop::Due, cx).flex_none().child(pill(
                            Some(lead),
                            label,
                            60.,
                            cx,
                        )))
                    })
                    .when_some(rd.estimate, |d, e| {
                        let lead = icon("target", 12., t.colors.text_tertiary).into_any_element();
                        d.child(pill_trigger(Prop::Estimate, cx).flex_none().child(pill(
                            Some(lead),
                            e,
                            32.,
                            cx,
                        )))
                    })
                    .when_some(rd.project.filter(|_| props.project), |d, (n, c, ic)| {
                        let chip = pill(
                            Some(ui::project_tile(ic, c.h, 14.).into_any_element()),
                            n,
                            84.,
                            cx,
                        );
                        d.child(
                            pill_trigger(Prop::Project, cx)
                                .flex_none()
                                .flex()
                                .child(chip),
                        )
                    })
                    .when(props.labels && !rd.labels.is_empty(), |d| {
                        let labels = rd.labels;
                        let named = if self.nav.win_w < NARROW_WIN {
                            1
                        } else {
                            NAMED_LABELS
                        };
                        let wrap = pill_trigger(Prop::Labels, cx)
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(2.));
                        if labels.len() > named {
                            let colors: Vec<Hsla> = labels.iter().map(|l| l.1).collect();
                            return d.child(wrap.child(labels_pill(&colors, cx)));
                        }
                        d.child(
                            wrap.children(labels.into_iter().map(|(n, c)| label_pill(n, c, cx))),
                        )
                    })
                    .when_some(rd.subs, |d, (done, total)| {
                        d.child(
                            pill(
                                Some(
                                    icon("status-progress", 14., t.colors.accent)
                                        .into_any_element(),
                                ),
                                format!("{done}/{total}"),
                                40.,
                                cx,
                            )
                            .flex_none(),
                        )
                    })
                    .when(rd.blocked, |d| {
                        d.child(
                            div()
                                .id(("blocked", item_ix))
                                .h(px(PILL_RADIUS * 2.))
                                .flex()
                                .flex_none()
                                .items_center()
                                .tooltip_with_shortcut(
                                    i18n::t(i18n::MAC_LISTS_BLOCKED_BY_AN_UNFINISHED_ISSUE),
                                    None,
                                )
                                .child(icon("relation-blocks", 14., t.colors.warn)),
                        )
                    }),
            )
            .when(props.assignee, |d| {
                let avatar_ = match rd.assignee {
                    Some((n, ag)) => avatar(&n, ag, 18.).into_any_element(),
                    None => icon("circle-user-round", 18., t.colors.text_quaternary)
                        .opacity(0.8)
                        .into_any_element(),
                };
                d.child(div().ml(px(11.)).flex_none().child(glyph_trigger(
                    &app,
                    "row",
                    Prop::Assignee,
                    id,
                    18.,
                    avatar_,
                    cx,
                )))
            })
            .when(props.time_in_status, |d| {
                let held = duration_text(display_now_ms() - rd.state_since);
                let says = i18n::fill(i18n::t(i18n::MAC_LISTS_IN_STATUS_FOR), "held", &held);
                d.child(
                    div()
                        .id(("row-held", item_ix))
                        .ml(px(10.))
                        .w(px(44.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(4.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .tooltip_with_shortcut(says, None)
                        .child(icon("clock", 12., t.colors.text_meta))
                        .child(held),
                )
            })
            .when(props.updated, |d| {
                let day = fmt_day(rd.updated);
                let says = i18n::fill(i18n::t(i18n::MAC_LISTS_UPDATED_DAY), "day", &day);
                d.child(
                    div()
                        .id(("row-updated", item_ix))
                        .ml(px(10.))
                        .w(px(36.))
                        .flex_none()
                        .flex()
                        .justify_end()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .tooltip_with_shortcut(says, None)
                        .child(day),
                )
            })
            .when(props.created, |d| {
                d.child(
                    div()
                        .ml(px(10.))
                        .w(px(36.))
                        .flex_none()
                        .flex()
                        .justify_end()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .child(fmt_day(rd.created)),
                )
            })
            .children(shared::row_flash::row_flash(
                id,
                t.radii.md,
                t.colors.canvas,
                None,
            ))
            .into_any_element()
    }
}
